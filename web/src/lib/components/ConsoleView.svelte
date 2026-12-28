<script lang="ts">
  import { onDestroy, onMount } from 'svelte';
  import { Terminal } from '@xterm/xterm';
  import { FitAddon } from '@xterm/addon-fit';
  import { api, formatBytes, type Server, type ServerStats } from '../api';
  import DoctorView from './DoctorView.svelte';
  import FileManagerView from './FileManagerView.svelte';
  import ModsView from './ModsView.svelte';
  import PlayersView from './PlayersView.svelte';
  import ServerAdminTab from './ServerAdminTab.svelte';
  import Sparkline from './Sparkline.svelte';

  interface Props {
    server: Server;
    onBack: () => void;
    onRefresh: () => void;
  }

  let { server, onBack, onRefresh }: Props = $props();
  let subTab = $state<
    'console' | 'files' | 'mods' | 'players' | 'doctor' | 'backups' | 'schedules' | 'subusers' | 'network'
  >('console');

  let termContainer: HTMLDivElement | undefined = $state();
  let terminal: Terminal | null = null;
  let fitAddon: FitAddon | null = null;
  let ws: WebSocket | null = null;

  let wsStatus = $state<'connecting' | 'connected' | 'disconnected'>('connecting');
  let commandInput = $state('');
  let liveState = $state<Server['state']>('offline');
  let stats = $state<ServerStats>({
    cpu_percent: 0,
    memory_bytes: 0,
    memory_limit_bytes: 0,
    network_rx_bytes: 0,
    network_tx_bytes: 0,
    disk_bytes: 0,
    uptime_secs: 0,
    state: 'offline',
  });

  $effect(() => {
    liveState = server.state;
    stats.memory_limit_bytes = server.limits.memory_mb * 1024 * 1024;
    stats.state = server.state;
  });

  let cpuHistory = $state<number[]>(Array(30).fill(0));
  let ramHistory = $state<number[]>(Array(30).fill(0));

  async function connectConsole() {
    wsStatus = 'connecting';
    try {
      const { token, ws_url } = await api.consoleToken(server.id);
      const url = `${ws_url}?token=${encodeURIComponent(token)}`;
      ws = new WebSocket(url);

      ws.onopen = () => {
        wsStatus = 'connected';
        terminal?.writeln('\x1b[36m[Kestrel Core]\x1b[0m Connecté au flux temps réel du nœud.');
      };

      ws.onmessage = (event) => {
        try {
          const msg = JSON.parse(event.data);
          if (msg.type === 'console_output' && Array.isArray(msg.lines)) {
            for (const line of msg.lines) {
              terminal?.write(line.replace(/\r?\n/g, '\r\n'));
            }
          } else if (msg.type === 'stats') {
            stats = msg;
            liveState = msg.state;
            cpuHistory = [...cpuHistory.slice(1), msg.cpu_percent];
            const ramMb = msg.memory_bytes / (1024 * 1024);
            ramHistory = [...ramHistory.slice(1), ramMb];
          } else if (msg.type === 'state_change') {
            liveState = msg.state;
          } else if (msg.type === 'error') {
            terminal?.writeln(`\x1b[31m[Erreur]\x1b[0m ${msg.message}`);
          }
        } catch {
          // ignore malformed frames
        }
      };

      ws.onclose = () => {
        wsStatus = 'disconnected';
        terminal?.writeln('\x1b[33m[Kestrel Core]\x1b[0m Flux temps réel déconnecté.');
      };

      ws.onerror = () => {
        wsStatus = 'disconnected';
      };
    } catch (err) {
      wsStatus = 'disconnected';
      terminal?.writeln(
        `\x1b[31m[Kestrel Core]\x1b[0m Impossible de joindre le daemon : ${err instanceof Error ? err.message : String(err)}`
      );
    }
  }

  function sendCommand(e: Event) {
    e.preventDefault();
    const cmd = commandInput.trim();
    if (!cmd) return;
    if (ws && ws.readyState === WebSocket.OPEN) {
      ws.send(JSON.stringify({ type: 'send_command', command: cmd }));
      terminal?.writeln(`\x1b[38;5;208m> ${cmd}\x1b[0m`);
    }
    commandInput = '';
  }

  async function triggerPower(action: 'start' | 'stop' | 'restart' | 'kill') {
    if (ws && ws.readyState === WebSocket.OPEN) {
      ws.send(JSON.stringify({ type: 'power', action }));
    } else {
      try {
        const res = await api.powerServer(server.id, action);
        liveState = res.state;
        onRefresh();
      } catch (err) {
        terminal?.writeln(
          `\x1b[31m[Erreur]\x1b[0m ${err instanceof Error ? err.message : String(err)}`
        );
      }
    }
  }

  onMount(() => {
    terminal = new Terminal({
      cursorBlink: true,
      fontSize: 13,
      fontFamily: '"JetBrains Mono", "Fira Code", Consolas, monospace',
      theme: {
        background: '#080B12',
        foreground: '#E2E8F0',
        cursor: '#F97316',
        cyan: '#06B6D4',
        yellow: '#F97316',
        red: '#EF4444',
      },
    });
    fitAddon = new FitAddon();
    terminal.loadAddon(fitAddon);

    if (termContainer) {
      terminal.open(termContainer);
      fitAddon.fit();
    }

    const onResize = () => fitAddon?.fit();
    window.addEventListener('resize', onResize);
    connectConsole();

    return () => {
      window.removeEventListener('resize', onResize);
    };
  });

  onDestroy(() => {
    ws?.close();
    terminal?.dispose();
  });
</script>

<div class="space-y-6">
  <!-- Header & Power Controls -->
  <div class="flex flex-wrap items-center justify-between gap-4">
    <div class="flex items-center gap-3">
      <button
        onclick={onBack}
        class="rounded-lg border border-slate-700/70 bg-slate-900/70 px-3 py-1.5 text-sm text-slate-300 hover:border-slate-500 hover:text-white"
      >
        ← Retour
      </button>
      <div>
        <div class="flex items-center gap-2.5">
          <h2 class="text-xl font-bold text-white">{server.name}</h2>
          <span
            class="rounded-full px-2.5 py-0.5 text-xs font-semibold uppercase tracking-wide {liveState ===
            'running'
              ? 'bg-emerald-500/15 text-emerald-400 border border-emerald-500/30'
              : 'bg-slate-700/40 text-slate-300 border border-slate-600/40'}"
          >
            {liveState}
          </span>
          <span
            class="rounded-full px-2 py-0.5 text-[11px] {wsStatus === 'connected'
              ? 'bg-cyan-500/15 text-cyan-300'
              : 'bg-orange-500/15 text-orange-300'}"
          >
            WS: {wsStatus}
          </span>
        </div>
        <p class="text-xs text-slate-400">{server.image} · {server.id}</p>
      </div>
    </div>

    <div class="flex flex-wrap items-center gap-2">
      <button
        onclick={() => triggerPower('start')}
        class="rounded-lg bg-emerald-600/90 px-3.5 py-2 text-xs font-semibold text-white hover:bg-emerald-500"
      >
        Démarrer
      </button>
      <button
        onclick={() => triggerPower('restart')}
        class="rounded-lg bg-[#06B6D4]/90 px-3.5 py-2 text-xs font-semibold text-slate-950 hover:bg-[#06B6D4]"
      >
        Redémarrer
      </button>
      <button
        onclick={() => triggerPower('stop')}
        class="rounded-lg bg-[#F97316]/90 px-3.5 py-2 text-xs font-semibold text-white hover:bg-[#F97316]"
      >
        Arrêter
      </button>
      <button
        onclick={() => triggerPower('kill')}
        class="rounded-lg border border-red-500/40 bg-red-500/15 px-3.5 py-2 text-xs font-semibold text-red-400 hover:bg-red-500/25"
      >
        Kill
      </button>
    </div>
  </div>

  <!-- Sub-tabs -->
  <div class="flex flex-wrap gap-2 border-b border-slate-800 pb-3">
    <button
      onclick={() => (subTab = 'console')}
      class="rounded-lg px-3.5 py-1.5 text-xs font-semibold transition {subTab === 'console'
        ? 'bg-[#F97316]/15 text-[#F97316] border border-[#F97316]/30'
        : 'text-slate-400 hover:text-white'}"
    >
      Console & Métriques
    </button>
    <button
      onclick={() => (subTab = 'files')}
      class="rounded-lg px-3.5 py-1.5 text-xs font-semibold transition {subTab === 'files'
        ? 'bg-[#06B6D4]/15 text-[#06B6D4] border border-[#06B6D4]/30'
        : 'text-slate-400 hover:text-white'}"
    >
      Fichiers & SFTP
    </button>
    <button
      onclick={() => (subTab = 'mods')}
      class="rounded-lg px-3.5 py-1.5 text-xs font-semibold transition {subTab === 'mods'
        ? 'bg-[#F97316]/15 text-[#F97316] border border-[#F97316]/30'
        : 'text-slate-400 hover:text-white'}"
    >
      Mods & Plugins
    </button>
    <button
      onclick={() => (subTab = 'players')}
      class="rounded-lg px-3.5 py-1.5 text-xs font-semibold transition {subTab === 'players'
        ? 'bg-[#F97316]/15 text-[#F97316] border border-[#F97316]/30'
        : 'text-slate-400 hover:text-white'}"
    >
      Joueurs & Staging
    </button>
    <button
      onclick={() => (subTab = 'doctor')}
      class="rounded-lg px-3.5 py-1.5 text-xs font-semibold transition {subTab === 'doctor'
        ? 'bg-[#06B6D4]/15 text-[#06B6D4] border border-[#06B6D4]/30'
        : 'text-slate-400 hover:text-white'}"
    >
      Doctor & Partage
    </button>
    <button
      onclick={() => (subTab = 'backups')}
      class="rounded-lg px-3.5 py-1.5 text-xs font-semibold transition {subTab === 'backups'
        ? 'bg-[#F97316]/15 text-[#F97316] border border-[#F97316]/30'
        : 'text-slate-400 hover:text-white'}"
    >
      Sauvegardes
    </button>
    <button
      onclick={() => (subTab = 'schedules')}
      class="rounded-lg px-3.5 py-1.5 text-xs font-semibold transition {subTab === 'schedules'
        ? 'bg-[#06B6D4]/15 text-[#06B6D4] border border-[#06B6D4]/30'
        : 'text-slate-400 hover:text-white'}"
    >
      Tâches planifiées
    </button>
    <button
      onclick={() => (subTab = 'subusers')}
      class="rounded-lg px-3.5 py-1.5 text-xs font-semibold transition {subTab === 'subusers'
        ? 'bg-[#F97316]/15 text-[#F97316] border border-[#F97316]/30'
        : 'text-slate-400 hover:text-white'}"
    >
      Sous-utilisateurs
    </button>
    <button
      onclick={() => (subTab = 'network')}
      class="rounded-lg px-3.5 py-1.5 text-xs font-semibold transition {subTab === 'network'
        ? 'bg-[#06B6D4]/15 text-[#06B6D4] border border-[#06B6D4]/30'
        : 'text-slate-400 hover:text-white'}"
    >
      Réseau
    </button>
  </div>

  {#if subTab === 'files'}
    <FileManagerView serverId={server.id} />
  {:else if subTab === 'mods'}
    <ModsView serverId={server.id} />
  {:else if subTab === 'players'}
    <PlayersView {server} onCloned={onRefresh} />
  {:else if subTab === 'doctor'}
    <DoctorView serverId={server.id} />
  {:else if subTab === 'backups' || subTab === 'schedules' || subTab === 'subusers' || subTab === 'network'}
    <ServerAdminTab {server} section={subTab} />
  {:else}
  <!-- Live Telemetry Cards -->
  <div class="grid grid-cols-1 gap-4 sm:grid-cols-2 xl:grid-cols-4">
    <div class="kestrel-card rounded-xl p-4">
      <div class="flex items-center justify-between text-xs text-slate-400">
        <span>CPU</span>
        <span class="font-mono text-sm font-semibold text-[#F97316]">
          {stats.cpu_percent.toFixed(1)}%
          {#if server.limits.cpu_percent > 0}
            <span class="text-slate-500">/ {server.limits.cpu_percent}%</span>
          {/if}
        </span>
      </div>
      <div class="mt-2">
        <Sparkline
          values={cpuHistory}
          max={server.limits.cpu_percent || 100}
          color="#F97316"
        />
      </div>
    </div>

    <div class="kestrel-card rounded-xl p-4">
      <div class="flex items-center justify-between text-xs text-slate-400">
        <span>Mémoire RAM</span>
        <span class="font-mono text-sm font-semibold text-[#06B6D4]">
          {formatBytes(stats.memory_bytes)}
          <span class="text-slate-500">/ {server.limits.memory_mb} MiB</span>
        </span>
      </div>
      <div class="mt-2">
        <Sparkline values={ramHistory} max={server.limits.memory_mb} color="#06B6D4" />
      </div>
    </div>

    <div class="kestrel-card rounded-xl p-4 flex flex-col justify-between">
      <span class="text-xs text-slate-400">Réseau (RX / TX)</span>
      <div class="mt-3 space-y-1 font-mono text-sm">
        <div class="flex justify-between">
          <span class="text-slate-500">Entrant</span>
          <span class="text-cyan-300">{formatBytes(stats.network_rx_bytes)}</span>
        </div>
        <div class="flex justify-between">
          <span class="text-slate-500">Sortant</span>
          <span class="text-orange-300">{formatBytes(stats.network_tx_bytes)}</span>
        </div>
      </div>
    </div>

    <div class="kestrel-card rounded-xl p-4 flex flex-col justify-between">
      <span class="text-xs text-slate-400">Stockage</span>
      <div class="mt-3">
        <div class="font-mono text-lg font-semibold text-white">
          {formatBytes(stats.disk_bytes)}
        </div>
        <p class="text-xs text-slate-500">Limite : {server.limits.disk_mb} MiB</p>
      </div>
    </div>
  </div>

  <!-- Real-time Terminal -->
  <div class="kestrel-card overflow-hidden rounded-xl">
    <div class="flex items-center justify-between border-b border-slate-800 px-4 py-2.5">
      <span class="text-xs font-semibold uppercase tracking-wider text-slate-400">
        Console en temps réel
      </span>
      <button
        onclick={connectConsole}
        class="text-xs text-[#06B6D4] hover:underline"
      >
        Reconnecter
      </button>
    </div>
    <div bind:this={termContainer} class="h-[380px] w-full bg-[#080B12] p-2"></div>
    <form
      onsubmit={sendCommand}
      class="flex items-center gap-2 border-t border-slate-800 bg-[#0B0F17] p-3"
    >
      <span class="font-mono text-sm font-bold text-[#F97316]">$</span>
      <input
        bind:value={commandInput}
        type="text"
        placeholder="Envoyer une commande au serveur..."
        class="flex-1 bg-transparent font-mono text-sm text-white placeholder-slate-500 focus:outline-none"
      />
      <button type="submit" class="kestrel-btn-primary rounded-lg px-4 py-1.5 text-xs">
        Envoyer
      </button>
    </form>
  </div>
  {/if}
</div>
