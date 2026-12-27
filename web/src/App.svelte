<script lang="ts">
  import { onDestroy, onMount } from 'svelte';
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
  import CommandPalette from './lib/components/CommandPalette.svelte';
  import ConsoleView from './lib/components/ConsoleView.svelte';
  import EggsView from './lib/components/EggsView.svelte';
  import IntegrationsView from './lib/components/IntegrationsView.svelte';
  import KestrelMeshView from './lib/components/KestrelMeshView.svelte';
  import NodesView from './lib/components/NodesView.svelte';
  import ProfileView from './lib/components/ProfileView.svelte';
  import PublicStatusView from './lib/components/PublicStatusView.svelte';

  let user = $state<UserPublic | null>(null);
  let checkingAuth = $state(true);

  // Separate User Mode vs Admin Mode (Admin Mode only accessible from bottom-left profile popup)
  let adminMode = $state(false);
  let profileMenuOpen = $state(false);
  let cmdPaletteOpen = $state(false);
  let publicStatusRoute = $state(window.location.pathname === '/status');
  let lang = $state<'fr' | 'en'>((localStorage.getItem('kestrel_lang') as 'fr' | 'en') || 'fr');
  let tab = $state<
    'servers' | 'mesh' | 'status' | 'profile' | 'admin' | 'nodes' | 'eggs' | 'integrations'
  >('servers');

  function toggleLang() {
    lang = lang === 'fr' ? 'en' : 'fr';
    localStorage.setItem('kestrel_lang', lang);
  }

  function onGlobalKeydown(e: KeyboardEvent) {
    if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'k') {
      e.preventDefault();
      cmdPaletteOpen = !cmdPaletteOpen;
    }
  }

  function handlePaletteNavigate(
    dest: 'servers' | 'mesh' | 'status' | 'profile' | 'admin' | 'nodes' | 'eggs' | 'integrations'
  ) {
    selectedServer = null;
    if (dest === 'admin' || dest === 'nodes' || dest === 'eggs' || dest === 'integrations') {
      adminMode = true;
    } else {
      adminMode = false;
    }
    tab = dest;
  }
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
    window.addEventListener('keydown', onGlobalKeydown);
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

  onDestroy(() => {
    window.removeEventListener('keydown', onGlobalKeydown);
  });

  async function handleAuthenticated(u: UserPublic) {
    user = u;
    adminMode = false;
    tab = 'servers';
    await refreshAll();
  }

  function enterAdminMode() {
    adminMode = true;
    tab = 'admin';
    selectedServer = null;
    profileMenuOpen = false;
  }

  function exitAdminMode() {
    adminMode = false;
    tab = 'servers';
    selectedServer = null;
    profileMenuOpen = false;
  }

  function openProfile() {
    adminMode = false;
    tab = 'profile';
    selectedServer = null;
    profileMenuOpen = false;
  }

  function logout() {
    setStoredToken(null);
    user = null;
    adminMode = false;
    selectedServer = null;
    profileMenuOpen = false;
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

{#if publicStatusRoute}
  <PublicStatusView
    onBack={() => {
      publicStatusRoute = false;
      window.history.pushState({}, '', '/');
    }}
  />
{:else if checkingAuth}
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
      <div class="mb-5 flex items-center gap-3.5 px-1">
        <div class="relative">
          <div class="absolute -inset-0.5 rounded-2xl bg-gradient-to-br from-[#F97316] to-[#06B6D4] opacity-75 blur-[3px]"></div>
          <img
            src="/logo.jpg"
            alt="Kestrel Core"
            class="relative h-11 w-11 rounded-xl border border-white/10"
          />
        </div>
        <div>
          <div class="text-base font-extrabold tracking-wide text-white">
            KESTREL <span class="bg-gradient-to-r from-[#F97316] to-[#FB923C] bg-clip-text text-transparent">CORE</span>
          </div>
          <div class="text-[10px] font-semibold uppercase tracking-[0.2em] text-[#06B6D4]">
            {adminMode ? 'Admin Control' : 'Multi-Node Engine'}
          </div>
        </div>
      </div>

      <!-- Command Palette Quick Trigger (Ctrl+K) -->
      <button
        onclick={() => (cmdPaletteOpen = true)}
        class="mb-5 flex w-full items-center justify-between rounded-xl border border-slate-800 bg-[#0B0F17]/90 px-3.5 py-2 text-xs text-slate-400 transition hover:border-[#F97316]/50 hover:text-white"
      >
        <span>{lang === 'fr' ? 'Commande rapide...' : 'Quick command...'}</span>
        <span class="rounded bg-slate-800 px-1.5 py-0.5 font-mono text-[10px] text-[#06B6D4]">Ctrl+K</span>
      </button>

      <nav class="flex-1 space-y-2">
        {#if adminMode && user.role === 'admin'}
          <button
            onclick={exitAdminMode}
            class="mb-3 flex w-full items-center gap-2 rounded-xl border border-slate-700/80 bg-slate-900/70 px-3.5 py-2 text-xs font-semibold text-slate-300 hover:border-[#06B6D4]/50 hover:text-white"
          >
            ← Retour Espace Utilisateur
          </button>

          <div class="mb-2 flex items-center justify-between px-3">
            <span class="text-[10px] font-bold uppercase tracking-[0.18em] text-[#F97316]">
              Administration
            </span>
            <span class="rounded bg-[#F97316]/20 px-1.5 py-0.5 text-[9px] font-extrabold text-[#F97316]">
              ADMIN
            </span>
          </div>

          <button
            onclick={() => {
              tab = 'admin';
              selectedServer = null;
            }}
            class="flex w-full items-center justify-between rounded-xl px-3.5 py-2.5 text-sm font-semibold transition {tab ===
            'admin'
              ? 'bg-gradient-to-r from-[#F97316]/25 to-[#F97316]/5 text-white border border-[#F97316]/50 shadow-[0_0_20px_-6px_rgba(249,115,22,0.55)]'
              : 'text-slate-300 hover:bg-slate-800/60 hover:text-white'}"
          >
            <span class="flex items-center gap-2.5">
              <span class="h-2 w-2 rounded-full bg-[#F97316]"></span>
              Cluster & Utilisateurs
            </span>
          </button>

          <button
            onclick={() => {
              tab = 'nodes';
              selectedServer = null;
            }}
            class="flex w-full items-center justify-between rounded-xl px-3.5 py-2.5 text-sm font-semibold transition {tab ===
            'nodes'
              ? 'bg-gradient-to-r from-[#06B6D4]/25 to-cyan-600/10 text-white border border-[#06B6D4]/50 shadow-[0_0_20px_-6px_rgba(6,182,212,0.55)]'
              : 'text-slate-300 hover:bg-slate-800/60 hover:text-white'}"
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
              ? 'bg-gradient-to-r from-[#F97316]/20 to-[#06B6D4]/15 text-white border border-[#F97316]/45'
              : 'text-slate-300 hover:bg-slate-800/60 hover:text-white'}"
          >
            <span class="flex items-center gap-2.5">
              <span class="h-2 w-2 rounded-full bg-[#FB923C]"></span>
              Modèles / Eggs
            </span>
            <span class="rounded-md bg-[#F97316]/20 px-2 py-0.5 font-mono text-xs text-[#FB923C]">
              {eggs.length}
            </span>
          </button>

          <button
            onclick={() => {
              tab = 'integrations';
              selectedServer = null;
            }}
            class="flex w-full items-center justify-between rounded-xl px-3.5 py-2.5 text-sm font-semibold transition {tab ===
            'integrations'
              ? 'bg-gradient-to-r from-[#06B6D4]/25 to-[#F97316]/10 text-white border border-[#06B6D4]/50'
              : 'text-slate-300 hover:bg-slate-800/60 hover:text-white'}"
          >
            <span class="flex items-center gap-2.5">
              <span class="h-2 w-2 rounded-full bg-[#06B6D4]"></span>
              {lang === 'fr' ? 'Cloud, Alertes & Audit' : 'Cloud, Alerts & Audit'}
            </span>
          </button>
        {:else}
          <div class="mb-2 px-3 text-[10px] font-bold uppercase tracking-[0.18em] text-slate-500">
            Mon Espace
          </div>

          <button
            onclick={() => {
              tab = 'servers';
              selectedServer = null;
            }}
            class="flex w-full items-center justify-between rounded-xl px-3.5 py-2.5 text-sm font-semibold transition {tab ===
            'servers'
              ? 'bg-gradient-to-r from-[#F97316]/25 to-[#F97316]/5 text-white border border-[#F97316]/45 shadow-[0_0_20px_-6px_rgba(249,115,22,0.5)]'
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
              tab = 'mesh';
              selectedServer = null;
            }}
            class="flex w-full items-center justify-between rounded-xl px-3.5 py-2.5 text-sm font-semibold transition {tab ===
            'mesh'
              ? 'bg-gradient-to-r from-[#06B6D4]/25 to-cyan-600/10 text-white border border-[#06B6D4]/45 shadow-[0_0_20px_-6px_rgba(6,182,212,0.5)]'
              : 'text-slate-400 hover:bg-slate-800/60 hover:text-white'}"
          >
            <span class="flex items-center gap-2.5">
              <span class="h-2 w-2 rounded-full bg-[#06B6D4]"></span>
              Kestrel Mesh
            </span>
            <span class="rounded-md bg-[#06B6D4]/20 px-1.5 py-0.5 font-mono text-[10px] text-[#06B6D4]">LIVE</span>
          </button>

          <button
            onclick={() => {
              tab = 'status';
              selectedServer = null;
            }}
            class="flex w-full items-center justify-between rounded-xl px-3.5 py-2.5 text-sm font-semibold transition {tab ===
            'status'
              ? 'bg-gradient-to-r from-[#F97316]/20 to-[#06B6D4]/15 text-white border border-[#06B6D4]/40'
              : 'text-slate-400 hover:bg-slate-800/60 hover:text-white'}"
          >
            <span class="flex items-center gap-2.5">
              <span class="h-2 w-2 rounded-full bg-[#FB923C]"></span>
              Statut Public
            </span>
          </button>
        {/if}
      </nav>

      <!-- Bottom-Left Profile Trigger + Popup Menu -->
      <div class="relative mt-4">
        {#if profileMenuOpen}
          <div class="kestrel-card absolute bottom-full left-0 right-0 z-30 mb-2 overflow-hidden rounded-xl border-[#F97316]/35 p-1.5 shadow-2xl">
            <button
              onclick={openProfile}
              class="flex w-full items-center justify-between rounded-lg px-3 py-2.5 text-left text-xs font-semibold text-slate-200 hover:bg-[#06B6D4]/15 hover:text-[#06B6D4]"
            >
              <span>Mon Profil</span>
              <span class="text-[10px] text-slate-500">Logo · MDP · 2FA</span>
            </button>

            {#if user.role === 'admin'}
              <button
                onclick={enterAdminMode}
                class="flex w-full items-center justify-between rounded-lg px-3 py-2.5 text-left text-xs font-semibold text-[#F97316] hover:bg-[#F97316]/15"
              >
                <span>Côté Admin</span>
                <span class="rounded bg-[#F97316]/20 px-1.5 py-0.5 text-[9px] font-extrabold">ADMIN</span>
              </button>
            {/if}

            <button
              onclick={toggleLang}
              class="flex w-full items-center justify-between rounded-lg px-3 py-2 text-left text-xs font-semibold text-slate-300 hover:bg-slate-800/70"
            >
              <span>{lang === 'fr' ? 'Langue' : 'Language'}</span>
              <span class="rounded bg-[#06B6D4]/20 px-1.5 py-0.5 font-mono text-[10px] text-[#06B6D4]">{lang.toUpperCase()}</span>
            </button>

            <div class="my-1 border-t border-slate-800"></div>

            <button
              onclick={logout}
              class="flex w-full items-center rounded-lg px-3 py-2 text-left text-xs font-semibold text-[#F97316] hover:bg-[#F97316]/15"
            >
              {lang === 'fr' ? 'Déconnexion' : 'Sign out'}
            </button>
          </div>
        {/if}

        <button
          onclick={() => (profileMenuOpen = !profileMenuOpen)}
          class="kestrel-card flex w-full items-center justify-between rounded-xl p-3 text-left transition hover:border-[#F97316]/50"
        >
          <div class="flex items-center gap-2.5">
            {#if user.avatar_url}
              <img
                src={user.avatar_url}
                alt={user.username}
                class="h-9 w-9 rounded-lg border border-[#F97316]/40 object-cover"
              />
            {:else}
              <div class="flex h-9 w-9 items-center justify-center rounded-lg bg-gradient-to-br from-[#F97316] to-[#EA580C] text-xs font-extrabold uppercase text-white">
                {user.username.slice(0, 2)}
              </div>
            {/if}
            <div>
              <div class="text-xs font-bold text-white">{user.username}</div>
              <div class="text-[10px] font-bold uppercase tracking-wider text-[#06B6D4]">
                {user.role}
              </div>
            </div>
          </div>
          <span class="text-xs text-slate-400">{profileMenuOpen ? '▾' : '▴'}</span>
        </button>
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
      {:else if tab === 'mesh'}
        <KestrelMeshView
          {nodes}
          {servers}
          onOpenServer={(s) => (selectedServer = s)}
        />
      {:else if tab === 'status'}
        <PublicStatusView onBack={() => (tab = 'servers')} />
      {:else if tab === 'profile'}
        <ProfileView {user} onUserUpdated={(u) => (user = u)} />
      {:else if adminMode && user.role === 'admin' && tab === 'admin'}
        <AdminView
          currentUser={user}
          onNavigate={(t) => (tab = t)}
          onUserUpdated={(u) => (user = u)}
        />
      {:else if adminMode && user.role === 'admin' && tab === 'nodes'}
        <NodesView {nodes} onRefresh={refreshAll} />
      {:else if adminMode && user.role === 'admin' && tab === 'eggs'}
        <EggsView {eggs} onRefresh={refreshAll} />
      {:else if adminMode && user.role === 'admin' && tab === 'integrations'}
        <IntegrationsView />
      {:else}
        <div class="space-y-6">
          <!-- Vibrant Hero Banner (100% Kestrel Orange + Cyan) -->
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
              <button
                onclick={() => (showCreateServer = !showCreateServer)}
                class="kestrel-btn-primary rounded-xl px-4 py-2.5 text-xs"
              >
                + Nouveau serveur
              </button>
            </div>
            <div class="kestrel-gradient-bar mt-5 h-1 w-full rounded-full opacity-80"></div>
          </div>

          <!-- Pure Kestrel Core Palette Stat Strip -->
          <div class="grid grid-cols-1 gap-4 sm:grid-cols-3">
            <div class="kestrel-card-orange rounded-2xl p-4">
              <div class="text-[11px] font-bold uppercase tracking-wider text-[#F97316]">Instances actives</div>
              <div class="mt-1.5 flex items-baseline gap-2">
                <span class="text-2xl font-black text-white">{runningServers}</span>
                <span class="text-xs text-slate-400">/ {servers.length} serveurs</span>
              </div>
            </div>
            <div class="kestrel-card-cyan rounded-2xl p-4">
              <div class="text-[11px] font-bold uppercase tracking-wider text-[#06B6D4]">Nœuds disponibles</div>
              <div class="mt-1.5 flex items-baseline gap-2">
                <span class="text-2xl font-black text-white">{onlineNodes}</span>
                <span class="text-xs text-slate-400">/ {nodes.length} machines VPS</span>
              </div>
            </div>
            <div class="kestrel-card-dual rounded-2xl p-4">
              <div class="text-[11px] font-bold uppercase tracking-wider text-[#FB923C]">Modèles / Eggs prêts</div>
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
            <form onsubmit={createServer} class="kestrel-card grid grid-cols-1 gap-4 rounded-2xl border-[#F97316]/35 p-5 md:grid-cols-3">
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
                      ? 'bg-[#06B6D4]/20 text-[#06B6D4] border border-[#06B6D4]/40'
                      : 'bg-slate-800 text-slate-400 border border-slate-700'}"
                  >
                    {server.state}
                  </span>
                </div>

                <div class="mt-4 flex items-center justify-between border-t border-slate-800 pt-3 font-mono text-xs text-slate-300">
                  <span class="text-[#F97316]">CPU {server.limits.cpu_percent}%</span>
                  <span class="text-[#06B6D4]">RAM {server.limits.memory_mb} MiB</span>
                  <span class="font-sans font-semibold text-white group-hover:text-[#F97316] transition">
                    Gérer →
                  </span>
                </div>
              </button>
            {:else}
              <div class="kestrel-card col-span-full rounded-2xl p-8 text-center">
                <h3 class="text-base font-bold text-white">Aucun serveur déployé pour le moment</h3>
                <p class="mt-1 text-xs text-slate-400">
                  Cliquez sur <strong class="text-[#F97316]">+ Nouveau serveur</strong> pour lancer votre première instance
                  {#if user.role === 'admin'}
                    , ou cliquez sur votre profil en bas à gauche pour ouvrir le <strong class="text-[#06B6D4]">Côté Admin</strong> et configurer vos nœuds VPS.
                  {/if}
                </p>
              </div>
            {/each}
          </div>
        </div>
      {/if}
    </main>
  </div>

  <CommandPalette
    open={cmdPaletteOpen}
    {user}
    {servers}
    onClose={() => (cmdPaletteOpen = false)}
    onSelectServer={(s) => (selectedServer = s)}
    onNavigate={handlePaletteNavigate}
  />
{/if}
