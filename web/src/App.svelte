<script lang="ts">
  import { onMount } from 'svelte';
  import {
    api,
    getStoredToken,
    setStoredToken,
    type EggTemplate,
    type Node,
    type Server,
    type UserPublic,
  } from './lib/api';
  import AuthScreen from './lib/components/AuthScreen.svelte';
  import ConsoleView from './lib/components/ConsoleView.svelte';
  import EggsView from './lib/components/EggsView.svelte';
  import NodesView from './lib/components/NodesView.svelte';
  import SecurityView from './lib/components/SecurityView.svelte';

  let user = $state<UserPublic | null>(null);
  let checkingAuth = $state(true);
  let tab = $state<'servers' | 'nodes' | 'eggs' | 'security'>('servers');
  let selectedServer = $state<Server | null>(null);

  let servers = $state<Server[]>([]);
  let nodes = $state<Node[]>([]);
  let eggs = $state<EggTemplate[]>([]);

  let showCreateServer = $state(false);
  let srvName = $state('');
  let srvNodeId = $state('');
  let srvEggId = $state('');
  let srvImage = $state('itzg/minecraft-server:java21');
  let srvRam = $state(2048);
  let srvCpu = $state(200);
  let srvDisk = $state(10240);
  let srvError = $state('');

  function applyEggSelection(id: string) {
    srvEggId = id;
    const found = eggs.find((e) => e.id === id);
    if (found) {
      srvImage = found.docker_image;
    }
  }

  async function refreshAll() {
    const [n, s, e] = await Promise.all([api.listNodes(), api.listServers(), api.listEggs()]);
    nodes = n;
    servers = s;
    eggs = e;
    if (!srvNodeId && n.length > 0) {
      srvNodeId = n[0].id;
    }
  }

  onMount(async () => {
    if (getStoredToken()) {
      try {
        user = await api.me();
        await refreshAll();
      } catch {
        setStoredToken(null);
      }
    }
    checkingAuth = false;
  });

  async function handleAuthenticated(u: UserPublic) {
    user = u;
    await refreshAll();
  }

  function logout() {
    setStoredToken(null);
    user = null;
    selectedServer = null;
  }

  async function createServer(e: Event) {
    e.preventDefault();
    srvError = '';
    try {
      await api.createServer({
        node_id: srvNodeId,
        name: srvName,
        image: srvImage,
        startup_command: [],
        env: {},
        limits: {
          memory_mb: Number(srvRam),
          swap_mb: 0,
          cpu_percent: Number(srvCpu),
          disk_mb: Number(srvDisk),
          pids_limit: 512,
          io_weight: 500,
          readonly_rootfs: false,
        },
        ports: [],
      });
      srvName = '';
      showCreateServer = false;
      await refreshAll();
    } catch (err) {
      srvError = err instanceof Error ? err.message : String(err);
    }
  }
</script>

{#if checkingAuth}
  <div class="flex min-h-screen items-center justify-center text-sm text-slate-400">
    Chargement de Kestrel Core...
  </div>
{:else if !user}
  <AuthScreen onAuthenticated={handleAuthenticated} />
{:else}
  <div class="flex min-h-screen">
    <!-- Sidebar -->
    <aside class="flex w-64 flex-col border-r border-slate-800/80 bg-[#090D14]/90 p-4">
      <div class="mb-8 flex items-center gap-3 px-2">
        <img
          src="/logo.jpg"
          alt="Kestrel Core"
          class="h-10 w-10 rounded-xl border border-[#F97316]/30"
        />
        <div>
          <div class="text-sm font-bold tracking-wide text-white">
            KESTREL <span class="text-[#F97316]">CORE</span>
          </div>
          <div class="text-[10px] uppercase tracking-widest text-slate-500">v0.1 · Multi-Node</div>
        </div>
      </div>

      <nav class="flex-1 space-y-1">
        <button
          onclick={() => {
            tab = 'servers';
            selectedServer = null;
          }}
          class="flex w-full items-center justify-between rounded-lg px-3 py-2.5 text-sm font-medium transition {tab ===
          'servers'
            ? 'bg-[#F97316]/15 text-[#F97316] border border-[#F97316]/30'
            : 'text-slate-400 hover:bg-slate-800/60 hover:text-white'}"
        >
          <span>Serveurs</span>
          <span class="font-mono text-xs opacity-70">{servers.length}</span>
        </button>

        <button
          onclick={() => {
            tab = 'nodes';
            selectedServer = null;
          }}
          class="flex w-full items-center justify-between rounded-lg px-3 py-2.5 text-sm font-medium transition {tab ===
          'nodes'
            ? 'bg-[#06B6D4]/15 text-[#06B6D4] border border-[#06B6D4]/30'
            : 'text-slate-400 hover:bg-slate-800/60 hover:text-white'}"
        >
          <span>Nœuds</span>
          <span class="font-mono text-xs opacity-70">{nodes.length}</span>
        </button>

        <button
          onclick={() => {
            tab = 'eggs';
            selectedServer = null;
          }}
          class="flex w-full items-center justify-between rounded-lg px-3 py-2.5 text-sm font-medium transition {tab ===
          'eggs'
            ? 'bg-[#F97316]/15 text-[#F97316] border border-[#F97316]/30'
            : 'text-slate-400 hover:bg-slate-800/60 hover:text-white'}"
        >
          <span>Modèles / Eggs</span>
          <span class="font-mono text-xs opacity-70">{eggs.length}</span>
        </button>

        <button
          onclick={() => {
            tab = 'security';
            selectedServer = null;
          }}
          class="flex w-full items-center justify-between rounded-lg px-3 py-2.5 text-sm font-medium transition {tab ===
          'security'
            ? 'bg-slate-800 text-white border border-slate-700'
            : 'text-slate-400 hover:bg-slate-800/60 hover:text-white'}"
        >
          <span>Sécurité & 2FA</span>
          {#if user.totp_enabled}
            <span class="h-2 w-2 rounded-full bg-emerald-400"></span>
          {/if}
        </button>
      </nav>

      <div class="border-t border-slate-800 pt-4">
        <div class="mb-2 flex items-center justify-between px-2">
          <div>
            <div class="text-xs font-semibold text-white">{user.username}</div>
            <div class="text-[11px] uppercase text-slate-500">{user.role}</div>
          </div>
          <button
            onclick={logout}
            class="rounded-md border border-slate-700 px-2.5 py-1 text-xs text-slate-300 hover:border-red-500/50 hover:text-red-400"
          >
            Quitter
          </button>
        </div>
      </div>
    </aside>

    <!-- Main Content -->
    <main class="flex-1 overflow-y-auto p-6 lg:p-8">
      {#if selectedServer}
        <ConsoleView
          server={selectedServer}
          onBack={() => (selectedServer = null)}
          onRefresh={refreshAll}
        />
      {:else if tab === 'nodes'}
        <NodesView {nodes} onRefresh={refreshAll} />
      {:else if tab === 'eggs'}
        <EggsView {eggs} onRefresh={refreshAll} />
      {:else if tab === 'security'}
        <SecurityView {user} onUserUpdated={(u) => (user = u)} />
      {:else}
        <div class="space-y-6">
          <div class="flex items-center justify-between">
            <div>
              <h2 class="text-xl font-bold text-white">Mes Serveurs</h2>
              <p class="text-xs text-slate-400">
                Pilotez vos instances en temps réel avec isolation stricte des ressources.
              </p>
            </div>
            <button
              onclick={() => (showCreateServer = !showCreateServer)}
              class="kestrel-btn-primary rounded-lg px-4 py-2 text-xs"
            >
              + Nouveau serveur
            </button>
          </div>

          {#if srvError}
            <div class="rounded-lg border border-red-500/30 bg-red-500/10 px-4 py-2.5 text-xs text-red-300">
              {srvError}
            </div>
          {/if}

          {#if showCreateServer}
            <form onsubmit={createServer} class="kestrel-card grid grid-cols-1 gap-4 rounded-xl p-5 md:grid-cols-3">
              <div>
                <label class="mb-1 block text-xs text-slate-300" for="srv-name">Nom du serveur</label>
                <input id="srv-name" bind:value={srvName} required placeholder="Minecraft Survie" class="w-full rounded-lg border border-slate-700 bg-[#0B0F17] px-3 py-2 text-sm text-white" />
              </div>
              <div>
                <label class="mb-1 block text-xs text-slate-300" for="srv-node">Nœud cible</label>
                <select id="srv-node" bind:value={srvNodeId} required class="w-full rounded-lg border border-slate-700 bg-[#0B0F17] px-3 py-2 text-sm text-white">
                  {#each nodes as n}
                    <option value={n.id}>{n.name} ({n.fqdn})</option>
                  {/each}
                </select>
              </div>
              <div>
                <label class="mb-1 block text-xs text-slate-300" for="srv-egg">Modèle / Egg</label>
                <select
                  id="srv-egg"
                  value={srvEggId}
                  onchange={(e) => applyEggSelection((e.target as HTMLSelectElement).value)}
                  class="w-full rounded-lg border border-slate-700 bg-[#0B0F17] px-3 py-2 text-sm text-white"
                >
                  <option value="">Personnalisé</option>
                  {#each eggs as egg}
                    <option value={egg.id}>{egg.name}</option>
                  {/each}
                </select>
              </div>
              <div>
                <label class="mb-1 block text-xs text-slate-300" for="srv-img">Image conteneur</label>
                <input id="srv-img" bind:value={srvImage} required class="w-full rounded-lg border border-slate-700 bg-[#0B0F17] px-3 py-2 text-sm text-white" />
              </div>
              <div>
                <label class="mb-1 block text-xs text-slate-300" for="srv-ram">RAM (MiB)</label>
                <input id="srv-ram" type="number" bind:value={srvRam} class="w-full rounded-lg border border-slate-700 bg-[#0B0F17] px-3 py-2 text-sm text-white" />
              </div>
              <div>
                <label class="mb-1 block text-xs text-slate-300" for="srv-cpu">CPU (%)</label>
                <input id="srv-cpu" type="number" bind:value={srvCpu} class="w-full rounded-lg border border-slate-700 bg-[#0B0F17] px-3 py-2 text-sm text-white" />
              </div>
              <div class="flex items-end">
                <button type="submit" class="kestrel-btn-primary w-full rounded-lg py-2 text-sm">
                  Déployer
                </button>
              </div>
            </form>
          {/if}

          <div class="grid grid-cols-1 gap-4 md:grid-cols-2 xl:grid-cols-3">
            {#each servers as server (server.id)}
              <button
                onclick={() => (selectedServer = server)}
                class="kestrel-card group rounded-xl p-5 text-left transition hover:border-[#F97316]/50"
              >
                <div class="flex items-start justify-between">
                  <div>
                    <h3 class="font-semibold text-white group-hover:text-[#F97316] transition">
                      {server.name}
                    </h3>
                    <p class="mt-0.5 text-xs text-slate-400">{server.image}</p>
                  </div>
                  <span
                    class="rounded-full px-2.5 py-0.5 text-[11px] font-semibold uppercase {server.state ===
                    'running'
                      ? 'bg-emerald-500/15 text-emerald-400'
                      : 'bg-slate-800 text-slate-400'}"
                  >
                    {server.state}
                  </span>
                </div>

                <div class="mt-4 flex items-center justify-between border-t border-slate-800 pt-3 font-mono text-xs text-slate-400">
                  <span>CPU {server.limits.cpu_percent}%</span>
                  <span>RAM {server.limits.memory_mb} MiB</span>
                  <span class="text-[#06B6D4]">Console →</span>
                </div>
              </button>
            {:else}
              <div class="kestrel-card col-span-full rounded-xl p-10 text-center text-sm text-slate-400">
                Aucun serveur déployé. Ajoutez d'abord un nœud dans l'onglet <strong>Nœuds</strong>, puis créez votre premier serveur.
              </div>
            {/each}
          </div>
        </div>
      {/if}
    </main>
  </div>
{/if}
