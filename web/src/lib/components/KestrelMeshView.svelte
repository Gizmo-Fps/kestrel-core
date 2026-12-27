<script lang="ts">
  import type { Node, Server } from '../api';

  interface Props {
    nodes: Node[];
    servers: Server[];
    onOpenServer: (s: Server) => void;
  }

  let { nodes, servers, onOpenServer }: Props = $props();

  let selectedNode = $state<Node | null>(null);

  // Compute radial coordinates for nodes around central Kestrel Core Hub (400, 230)
  const layoutNodes = $derived.by(() => {
    const cx = 400;
    const cy = 230;
    const radius = 155;
    return nodes.map((node, i) => {
      const angle = (i / Math.max(1, nodes.length)) * Math.PI * 2 - Math.PI / 2;
      const x = cx + Math.cos(angle) * radius;
      const y = cy + Math.sin(angle) * radius;
      const nodeServers = servers.filter((s) => s.node_id === node.id);
      const positionedServers = nodeServers.map((srv, sIdx) => {
        const sAngle = angle + (sIdx - (nodeServers.length - 1) / 2) * 0.45;
        return {
          srv,
          sx: x + Math.cos(sAngle) * 68,
          sy: y + Math.sin(sAngle) * 68,
        };
      });
      return { node, x, y, angle, servers: positionedServers };
    });
  });
</script>

<div class="space-y-6">
  <div class="kestrel-hero rounded-2xl p-6">
    <div class="flex flex-wrap items-center justify-between gap-4">
      <div>
        <div class="inline-flex items-center gap-2 rounded-full border border-[#06B6D4]/45 bg-[#06B6D4]/15 px-3 py-1 text-[11px] font-bold uppercase tracking-wider text-[#06B6D4]">
          <span class="h-2 w-2 rounded-full bg-[#06B6D4] animate-pulse"></span>
          Kestrel Mesh · Topologie Live
        </div>
        <h2 class="mt-2.5 text-2xl font-extrabold text-white">Carte interactive du cluster</h2>
        <p class="mt-1 text-xs text-slate-300">
          Visualisez en un coup d'œil vos liaisons chiffrées HMAC entre le Control Plane, vos VPS et vos serveurs.
        </p>
      </div>
      <div class="flex gap-3 font-mono text-xs">
        <span class="rounded-lg border border-[#F97316]/40 bg-[#F97316]/15 px-3 py-1.5 text-[#F97316]">
          {nodes.length} Nœuds
        </span>
        <span class="rounded-lg border border-[#06B6D4]/40 bg-[#06B6D4]/15 px-3 py-1.5 text-[#06B6D4]">
          {servers.length} Serveurs
        </span>
      </div>
    </div>
    <div class="kestrel-gradient-bar mt-4 h-1 w-full rounded-full opacity-80"></div>
  </div>

  <div class="grid grid-cols-1 gap-6 lg:grid-cols-3">
    <!-- Interactive SVG Topology -->
    <div class="kestrel-card relative overflow-hidden rounded-2xl p-4 lg:col-span-2">
      <svg viewBox="0 0 800 460" class="h-[420px] w-full">
        <defs>
          <radialGradient id="hubGlow" cx="50%" cy="50%" r="50%">
            <stop offset="0%" stop-color="#F97316" stop-opacity="0.35" />
            <stop offset="100%" stop-color="#070A11" stop-opacity="0" />
          </radialGradient>
        </defs>

        <!-- Radar Rings -->
        <circle cx="400" cy="230" r="155" fill="none" stroke="rgba(6, 182, 212, 0.14)" stroke-dasharray="4 6" />
        <circle cx="400" cy="230" r="215" fill="none" stroke="rgba(249, 115, 22, 0.10)" stroke-dasharray="2 8" />
        <circle cx="400" cy="230" r="95" fill="url(#hubGlow)" />

        <!-- Fiber Links & Nodes -->
        {#each layoutNodes as item (item.node.id)}
          <line
            x1="400"
            y1="230"
            x2={item.x}
            y2={item.y}
            stroke={item.node.status === 'online' ? '#06B6D4' : '#F97316'}
            stroke-width="2"
            stroke-opacity="0.55"
            stroke-dasharray="6 4"
          />

          <!-- Orbiting Servers -->
          {#each item.servers as { srv, sx, sy } (srv.id)}
            <line x1={item.x} y1={item.y} x2={sx} y2={sy} stroke="#F97316" stroke-opacity="0.35" stroke-width="1.5" />
            <g
              class="cursor-pointer"
              onclick={() => onOpenServer(srv)}
              role="button"
              tabindex="0"
              onkeydown={(e) => e.key === 'Enter' && onOpenServer(srv)}
            >
              <circle
                cx={sx}
                cy={sy}
                r="14"
                fill="#0B0F17"
                stroke={srv.state === 'running' ? '#06B6D4' : '#F97316'}
                stroke-width="2"
              />
              <text x={sx} y={sy + 26} text-anchor="middle" fill="#cbd5e1" font-size="10" font-family="monospace">
                {srv.name.slice(0, 12)}
              </text>
            </g>
          {/each}

          <!-- VPS Node -->
          <g
            class="cursor-pointer"
            onclick={() => (selectedNode = item.node)}
            role="button"
            tabindex="0"
            onkeydown={(e) => e.key === 'Enter' && (selectedNode = item.node)}
          >
            <circle
              cx={item.x}
              cy={item.y}
              r="24"
              fill="#0B0F17"
              stroke={item.node.status === 'online' ? '#06B6D4' : '#F97316'}
              stroke-width="2.5"
            />
            <text x={item.x} y={item.y + 4} text-anchor="middle" fill="#ffffff" font-size="10" font-weight="bold">
              VPS
            </text>
            <text x={item.x} y={item.y + 40} text-anchor="middle" fill="#f8fafc" font-size="11" font-weight="600">
              {item.node.name}
            </text>
          </g>
        {/each}

        <!-- Central Kestrel Core Hub -->
        <circle cx="400" cy="230" r="36" fill="#0B0F17" stroke="#F97316" stroke-width="3" />
        <text x="400" y="227" text-anchor="middle" fill="#ffffff" font-size="11" font-weight="800">
          KESTREL
        </text>
        <text x="400" y="241" text-anchor="middle" fill="#06B6D4" font-size="9" font-weight="700">
          CORE
        </text>
      </svg>

      {#if nodes.length === 0}
        <div class="pointer-events-none absolute inset-x-0 bottom-5 text-center text-xs text-slate-400">
          Ajoutez un nœud VPS dans le Côté Admin pour le voir apparaître en temps réel sur le radar.
        </div>
      {/if}
    </div>

    <!-- Live Inspector Sidebar -->
    <div class="kestrel-card rounded-2xl p-5 space-y-4">
      <h3 class="text-xs font-bold uppercase tracking-wider text-[#06B6D4]">Inspecteur Mesh</h3>
      {#if selectedNode}
        <div class="space-y-2 text-xs">
          <div class="text-base font-bold text-white">{selectedNode.name}</div>
          <div class="font-mono text-slate-400">
            {selectedNode.scheme}://{selectedNode.fqdn}:{selectedNode.daemon_port}
          </div>
          <div class="grid grid-cols-2 gap-2 pt-2">
            <div class="rounded-lg bg-[#0B0F17] p-2.5">
              <div class="text-[10px] text-slate-500">RAM</div>
              <div class="font-mono font-bold text-[#06B6D4]">{selectedNode.memory_mb} MiB</div>
            </div>
            <div class="rounded-lg bg-[#0B0F17] p-2.5">
              <div class="text-[10px] text-slate-500">Disque</div>
              <div class="font-mono font-bold text-[#F97316]">{selectedNode.disk_mb} MiB</div>
            </div>
          </div>
        </div>
      {:else}
        <p class="text-xs text-slate-400">
          Cliquez sur un nœud VPS sur la carte pour inspecter ses ressources, ou directement sur un serveur pour ouvrir sa console.
        </p>
      {/if}

      <div class="border-t border-slate-800 pt-4 space-y-2">
        <div class="text-[11px] font-bold uppercase text-slate-400">Serveurs du cluster</div>
        {#each servers as s (s.id)}
          <button
            onclick={() => onOpenServer(s)}
            class="flex w-full items-center justify-between rounded-lg bg-[#0B0F17] px-3 py-2 text-xs hover:border hover:border-[#F97316]/40"
          >
            <span class="font-semibold text-white">{s.name}</span>
            <span class="font-mono text-[10px] uppercase text-[#06B6D4]">{s.state}</span>
          </button>
        {:else}
          <p class="text-xs text-slate-500">Aucun serveur déployé.</p>
        {/each}
      </div>
    </div>
  </div>
</div>
