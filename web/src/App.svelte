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
  import AdminView from './lib/components/AdminView.svelte';
  import AuthScreen from './lib/components/AuthScreen.svelte';
  import ConsoleView from './lib/components/ConsoleView.svelte';
  import EggsView from './lib/components/EggsView.svelte';
  import NodesView from './lib/components/NodesView.svelte';
  import SecurityView from './lib/components/SecurityView.svelte';

  let user = $state<UserPublic | null>(null);
  let checkingAuth = $state(true);
  let tab = $state<'servers' | 'nodes' | 'eggs' | 'security' | 'admin'>('servers');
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

  const runningServers = $derived(servers.filter((s) => s.state === 'running').length);
  const onlineNodes = $derived(nodes.filter((n) => n.status === 'online').length);

  function applyEggSelection(id: string) {
    srvEggId = id;
    const found = eggs.find((e) => e.id === id);
    if (found) {
      srvImage = found.docker_image;
    }
  }

  async function refreshAll() {
    const [n, s, e] = await Promise.all([
      api.listNodes().catch(() => [] as Node[]),
      api.listServers().catch(() => [] as Server[]),
      api.listEggs().catch(() => [] as EggTemplate[]),
    ]);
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
  <div class="flex min-h-screen items-center justify-center text-sm text-slate-300">
    <div class="flex items-center gap-3">
      <img src="/logo.jpg" alt="Kestrel Core" class="h-10 w-10 rounded-xl animate-pulse" />
      <span>Chargement de Kestrel Core...</span>
    </div>
  </div>
{:else if !user}
  <AuthScreen onAuthenticated={handleAuthenticated} />
{:else}
  <div class="flex min-h-screen">
    <!-- Sidebar -->
    <aside class="flex w-72 flex-col border-r border-slate-800/90 bg-[#080C15]/95 p-5 backdrop-blur-xl">
      <div class="mb-7 flex items-center gap-3.5 px-1">
        <div class="relative">
          <div class="absolute -inset-0.5 rounded-2xl bg-gradient-to-br from-[#F97316] to-[#06B6D4] opacity-70 blur-[3px]"></div>
          <img
            src="/logo.jpg"
            alt="Kestrel Core"
            class="relative h-11 w-11 rounded-xl border border-white/10"
          />
        </div>
        <div>
          <div class="text-base font-extrabold tracking-wide text-white">
            KESTREL <span class="bg-gradient-to-r from-[#F97316] to-[#EF4444] bg-clip-text text-transparent">CORE</span>
          </div>
          <div class="text-[10px] font-semibold uppercase tracking-[0.2em] text-[#06B6D4]">
            Multi-Node Engine
          </div>
        </div>
      </div>

      <nav class="flex-1 space-y-6">
        <!-- User Section -->
        <div>
          <div class="mb-2 px-3 text-[10px] font-bold uppercase tracking-[0.18em] text-slate-500">
            Mon Espace
          </div>
          <div class="space-y-1.5">
            <button
              onclick={() => {
                tab = 'servers';
                selectedServer = null;
              }}
              class="flex w-full items-center justify-between rounded-xl px-3.5 py-2.5 text-sm font-semibold transition {tab ===
              'servers'
                ? 'bg-gradient-to-r from-[#F97316]/25 to-[#EF4444]/10 text-white border border-[#F97316]/40 shadow-[0_0_20px_-6px_rgba(249,115,22,0.5)]'
                : 'text-slate-400 hover:bg-slate-800/60 hover:text-white'}"
            >
              <span class="flex items-center gap-2.5">
                <span class="h-2 w-2 rounded-full bg-[#F97316]"></span>
                Mes Serveurs
              </span>
              <span class="rounded-md bg-[#F97316]/20 px-2 py-0.5 font-mono text-xs text-[#F97316]">
                {servers.length}
              </span>
            </button>

            <button
              onclick={() => {
                tab = 'security';
                selectedServer = null;
              }}
              class="flex w-full items-center justify-between rounded-xl px-3.5 py-2.5 text-sm font-semibold transition {tab ===
              'security'
                ? 'bg-gradient-to-r from-emerald-500/20 to-cyan-500/10 text-white border border-emerald-500/40'
                : 'text-slate-400 hover:bg-slate-800/60 hover:text-white'}"
            >
              <span class="flex items-center gap-2.5">
                <span class="h-2 w-2 rounded-full bg-emerald-400"></span>
                Sécurité & 2FA
              </span>
              {#if user.totp_enabled}
                <span class="rounded bg-emerald-500/20 px-1.5 py-0.5 text-[10px] font-bold text-emerald-300">ON</span>
              {/if}
            </button>
          </div>
        </div>

        <!-- Admin Section -->
        {#if user.role === 'admin'}
          <div>
            <div class="mb-2 flex items-center justify-between px-3">
              <span class="text-[10px] font-bold uppercase tracking-[0.18em] text-[#F97316]">
                Administration
              </span>
              <span class="rounded bg-[#F97316]/20 px-1.5 py-0.5 text-[9px] font-extrabold text-[#F97316]">
                ADMIN
              </span>
            </div>
            <div class="space-y-1.5">
              <button
                onclick={() => {
                  tab = 'admin';
                  selectedServer = null;
                }}
                class="flex w-full items-center justify-between rounded-xl px-3.5 py-2.5 text-sm font-semibold transition {tab ===
                'admin'
                  ? 'bg-gradient-to-r from-[#F97316]/25 via-[#EF4444]/15 to-[#06B6D4]/20 text-white border border-[#F97316]/50 shadow-[0_0_24px_-6px_rgba(249,115,22,0.55)]'
                  : 'text-slate-300 hover:bg-slate-800/60 hover:text-white'}"
              >
                <span class="flex items-center gap-2.5">
                  <span class="h-2 w-2 rounded-full bg-gradient-to-r from-[#F97316] to-[#06B6D4]"></span>
                  Panel Admin
                </span>
                <span class="text-[10px] font-bold text-[#06B6D4]">CLUSTER</span>
              </button>

              <button
                onclick={() => {
                  tab = 'nodes';
                  selectedServer = null;
                }}
                class="flex w-full items-center justify-between rounded-xl px-3.5 py-2.5 text-sm font-semibold transition {tab ===
                'nodes'
                  ? 'bg-gradient-to-r from-[#06B6D4]/25 to-blue-500/10 text-white border border-[#06B6D4]/45 shadow-[0_0_20px_-6px_rgba(6,182,212,0.5)]'
                  : 'text-slate-400 hover:bg-slate-800/60 hover:text-white'}"
              >
                <span class="flex items-center gap-2.5">
                  <span class="h-2 w-2 rounded-full bg-[#06B6D4]"></span>
                  Nœuds Multi-VPS
                </span>
                <span class="rounded-md bg-[#06B6D4]/20 px-2 py-0.5 font-mono text-xs text-[#06B6D4]">
                  {nodes.length}
                </span>
              </button>

              <button
                onclick={() => {
                  tab = 'eggs';
                  selectedServer = null;
                }}
                class="flex w-full items-center justify-between rounded-xl px-3.5 py-2.5 text-sm font-semibold transition {tab ===
                'eggs'
                  ? 'bg-gradient-to-r from-violet-500/25 to-[#06B6D4]/10 text-white border border-violet-500/45'
                  : 'text-slate-400 hover:bg-slate-800/60 hover:text-white'}"
              >
                <span class="flex items-center gap-2.5">
                  <span class="h-2 w-2 rounded-full bg-violet-400"></span>
                  Modèles / Eggs
                </span>
                <span class="rounded-md bg-violet-500/20 px-2 py-0.5 font-mono text-xs text-violet-300">
                  {eggs.length}
                </span>
              </button>
            </div>
          </div>
        {/if}
      </nav>

      <!-- Profile Footer -->
      <div class="kestrel-card mt-4 rounded-xl p-3">
        <div class="flex items-center justify-between gap-2">
          <div class="flex items-center gap-2.5">
            <div class="flex h-9 w-9 items-center justify-center rounded-lg bg-gradient-to-br from-[#F97316] to-[#EF4444] text-xs font-extrabold uppercase text-white">
              {user.username.slice(0, 2)}
            </div>
            <div>
              <div class="text-xs font-bold text-white">{user.username}</div>
              <div class="text-[10px] font-bold uppercase tracking-wider text-[#F97316]">
                {user.role}
              </div>
            </div>
          </div>
          <button
            onclick={logout}
            class="rounded-lg border border-slate-700/80 bg-slate-900/80 px-2.5 py-1.5 text-[11px] font-semibold text-slate-300 hover:border-red-500/50 hover:text-red-400"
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
      {:else if tab === 'admin' && user.role === 'admin'}
        <AdminView currentUser={user} onNavigate={(t) => (tab = t)} />
      {:else if tab === 'nodes'}
        <NodesView {nodes} onRefresh={refreshAll} />
      {:else if tab === 'eggs'}
        <EggsView {eggs} onRefresh={refreshAll} />
      {:else if tab === 'security'}
        <SecurityView {user} onUserUpdated={(u) => (user = u)} />
      {:else}
        <div class="space-y-6">
          <!-- Vibrant Hero Banner -->
          <div class="kestrel-hero rounded-2xl p-6">
            <div class="flex flex-wrap items-center justify-between gap-4">
              <div>
                <div class="inline-flex items-center gap-2 rounded-full border border-[#06B6D4]/40 bg-[#06B6D4]/15 px-3 py-1 text-[11px] font-bold uppercase tracking-wider text-[#06B6D4]">
                  <span class="h-2 w-2 rounded-full bg-[#06B6D4]"></span>
                  Tableau de bord · {user.username}
                </div>
                <h2 class="mt-3 text-2xl font-extrabold tracking-tight text-white">
                  Mes Serveurs
                </h2>
                <p class="mt-1 text-xs text-slate-300">
                  Pilotez vos instances en temps réel avec console ultra-fluide, sauvegardes et isolation stricte.
                </p>
              </div>
              <div class="flex flex-wrap items-center gap-2.5">
                {#if user.role === 'admin'}
                  <button
                    onclick={() => (tab = 'admin')}
                    class="kestrel-btn-cyan rounded-xl px-4 py-2.5 text-xs"
                  >
                    Ouvrir le Panel Admin
                  </button>
                {/if}
                <button
                  onclick={() => (showCreateServer = !showCreateServer)}
                  class="kestrel-btn-primary rounded-xl px-4 py-2.5 text-xs"
                >
                  + Nouveau serveur
                </button>
              </div>
            </div>
            <div class="kestrel-gradient-bar mt-5 h-1 w-full rounded-full opacity-80"></div>
          </div>

          <!-- Colorful Stat Strip -->
          <div class="grid grid-cols-1 gap-4 sm:grid-cols-3">
            <div class="kestrel-card-orange rounded-2xl p-4">
              <div class="text-[11px] font-bold uppercase tracking-wider text-orange-300">Instances actives</div>
              <div class="mt-1.5 flex items-baseline gap-2">
                <span class="text-2xl font-black text-white">{runningServers}</span>
                <span class="text-xs text-slate-400">/ {servers.length} serveurs</span>
              </div>
            </div>
            <div class="kestrel-card-cyan rounded-2xl p-4">
              <div class="text-[11px] font-bold uppercase tracking-wider text-cyan-300">Nœuds connectés</div>
              <div class="mt-1.5 flex items-baseline gap-2">
                <span class="text-2xl font-black text-white">{onlineNodes}</span>
                <span class="text-xs text-slate-400">/ {nodes.length} machines VPS</span>
              </div>
            </div>
            <div class="kestrel-card-violet rounded-2xl p-4">
              <div class="text-[11px] font-bold uppercase tracking-wider text-violet-300">Modèles / Eggs prêts</div>
              <div class="mt-1.5 flex items-baseline gap-2">
                <span class="text-2xl font-black text-white">{eggs.length}</span>
                <span class="text-xs text-slate-400">templates disponibles</span>
              </div>
            </div>
          </div>

          {#if srvError}
            <div class="rounded-xl border border-red-500/40 bg-red-500/15 px-4 py-2.5 text-xs text-red-200">
              {srvError}
            </div>
          {/if}

          {#if showCreateServer}
            <form onsubmit={createServer} class="kestrel-card grid grid-cols-1 gap-4 rounded-2xl border-[#F97316]/30 p-5 md:grid-cols-3">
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
              <div class="md:col-span-3 flex justify-end">
                <button type="submit" class="kestrel-btn-primary rounded-xl px-6 py-2.5 text-sm">
                  Déployer le serveur
                </button>
              </div>
            </form>
          {/if}

          <div class="grid grid-cols-1 gap-4 md:grid-cols-2 xl:grid-cols-3">
            {#each servers as server (server.id)}
              <button
                onclick={() => (selectedServer = server)}
                class="kestrel-card group rounded-2xl p-5 text-left transition hover:-translate-y-0.5 hover:border-[#F97316]/60 hover:shadow-[0_12px_32px_-12px_rgba(249,115,22,0.4)]"
              >
                <div class="flex items-start justify-between">
                  <div>
                    <h3 class="font-bold text-white transition group-hover:text-[#F97316]">
                      {server.name}
                    </h3>
                    <p class="mt-0.5 font-mono text-[11px] text-slate-400">{server.image}</p>
                  </div>
                  <span
                    class="rounded-full px-2.5 py-0.5 text-[11px] font-bold uppercase {server.state ===
                    'running'
                      ? 'bg-emerald-500/20 text-emerald-300 border border-emerald-500/40'
                      : 'bg-slate-800 text-slate-400 border border-slate-700'}"
                  >
                    {server.state}
                  </span>
                </div>

                <div class="mt-4 flex items-center justify-between border-t border-slate-800 pt-3 font-mono text-xs text-slate-300">
                  <span class="text-orange-300">CPU {server.limits.cpu_percent}%</span>
                  <span class="text-cyan-300">RAM {server.limits.memory_mb} MiB</span>
                  <span class="font-sans font-semibold text-[#06B6D4] group-hover:translate-x-0.5 transition">
                    Gérer →
                  </span>
                </div>
              </button>
            {:else}
              <!-- Rich 3-step Quickstart Onboarding -->
              <div class="kestrel-card col-span-full rounded-2xl p-6">
                <div class="mb-5 text-center">
                  <h3 class="text-base font-bold text-white">Prêt à lancer votre premier serveur ?</h3>
                  <p class="mt-1 text-xs text-slate-400">Suivez ces 3 étapes rapides pour démarrer votre infrastructure Kestrel Core.</p>
                </div>
                <div class="grid grid-cols-1 gap-4 md:grid-cols-3">
                  <button
                    onclick={() => (tab = 'nodes')}
                    class="kestrel-card-cyan rounded-xl p-4 text-left transition hover:scale-[1.01]"
                  >
                    <div class="text-xs font-extrabold uppercase text-[#06B6D4]">Étape 1</div>
                    <div class="mt-1 font-bold text-white">Connecter un nœud VPS</div>
                    <p class="mt-1 text-xs text-slate-400">Ajoutez votre machine et récupérez la config <code class="text-cyan-300">kestreld.toml</code>.</p>
                  </button>
                  <button
                    onclick={() => (tab = 'eggs')}
                    class="kestrel-card-violet rounded-xl p-4 text-left transition hover:scale-[1.01]"
                  >
                    <div class="text-xs font-extrabold uppercase text-violet-300">Étape 2</div>
                    <div class="mt-1 font-bold text-white">Choisir ou importer un Egg</div>
                    <p class="mt-1 text-xs text-slate-400">{eggs.length} modèles déjà prêts (Minecraft, Node.js, Python) ou import JSON.</p>
                  </button>
                  <button
                    onclick={() => (showCreateServer = true)}
                    class="kestrel-card-orange rounded-xl p-4 text-left transition hover:scale-[1.01]"
                  >
                    <div class="text-xs font-extrabold uppercase text-[#F97316]">Étape 3</div>
                    <div class="mt-1 font-bold text-white">Déployer un serveur</div>
                    <p class="mt-1 text-xs text-slate-400">Lancez votre conteneur isolé avec console live et sauvegardes.</p>
                  </button>
                </div>
              </div>
            {/each}
          </div>
        </div>
      {/if}
    </main>
  </div>
{/if}
