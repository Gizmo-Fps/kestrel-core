<script lang="ts">
  import { api, type Node, type NodeEnrollmentResponse } from '../api';

  interface Props {
    nodes: Node[];
    onRefresh: () => void;
  }

  let { nodes, onRefresh }: Props = $props();

  let showCreate = $state(false);
  let name = $state('');
  let fqdn = $state('127.0.0.1');
  let scheme = $state('http');
  let daemonPort = $state(8443);
  let memoryMb = $state(8192);
  let diskMb = $state(51200);
  let enrollment = $state<NodeEnrollmentResponse | null>(null);
  let feedback = $state('');

  // Quick port range allocation
  let allocNodeId = $state<string | null>(null);
  let allocIp = $state('0.0.0.0');
  let allocStart = $state(25565);
  let allocEnd = $state(25575);

  async function addPortRange(e: Event, nodeId: string) {
    e.preventDefault();
    feedback = '';
    try {
      await api.createNodeAllocations(nodeId, {
        ip: allocIp,
        start_port: Number(allocStart),
        end_port: Number(allocEnd),
      });
      allocNodeId = null;
      feedback = `Plage de ports ${allocIp}:${allocStart}-${allocEnd} ajoutée au nœud.`;
    } catch (err) {
      feedback = err instanceof Error ? err.message : String(err);
    }
  }

  async function createNode(e: Event) {
    e.preventDefault();
    feedback = '';
    try {
      enrollment = await api.createNode({
        name,
        fqdn,
        scheme,
        daemon_port: Number(daemonPort),
        memory_mb: Number(memoryMb),
        disk_mb: Number(diskMb),
      });
      name = '';
      showCreate = false;
      onRefresh();
    } catch (err) {
      feedback = err instanceof Error ? err.message : String(err);
    }
  }

  async function pingNode(id: string) {
    feedback = '';
    try {
      await api.checkNodeSystem(id);
      onRefresh();
    } catch (err) {
      feedback = err instanceof Error ? err.message : String(err);
      onRefresh();
    }
  }

  async function removeNode(id: string) {
    try {
      await api.deleteNode(id);
      onRefresh();
    } catch (err) {
      feedback = err instanceof Error ? err.message : String(err);
    }
  }
</script>

<div class="space-y-6">
  <div class="flex items-center justify-between">
    <div>
      <h2 class="text-xl font-bold text-white">Nœuds Multi-VPS</h2>
      <p class="text-xs text-slate-400">
        Connectez vos machines dédiées ou VPS via le daemon <code class="text-[#06B6D4]">kestreld</code>.
      </p>
    </div>
    <button
      onclick={() => (showCreate = !showCreate)}
      class="kestrel-btn-primary rounded-lg px-4 py-2 text-xs"
    >
      + Ajouter un nœud
    </button>
  </div>

  {#if feedback}
    <div class="rounded-lg border border-orange-500/30 bg-orange-500/10 px-4 py-2.5 text-xs text-orange-300">
      {feedback}
    </div>
  {/if}

  {#if enrollment}
    <div class="kestrel-card rounded-xl border-[#06B6D4]/40 p-5">
      <div class="flex items-center justify-between">
        <h3 class="text-sm font-bold text-[#06B6D4]">
          Nœud « {enrollment.node.name} » créé — Configuration kestreld.toml
        </h3>
        <button onclick={() => (enrollment = null)} class="text-xs text-slate-400 hover:text-white">
          Fermer
        </button>
      </div>
      <p class="mt-1 text-xs text-slate-400">
        Copiez cette configuration sur votre VPS (le secret n'est affiché qu'une seule fois) :
      </p>
      <pre class="mt-3 overflow-x-auto rounded-lg bg-[#080B12] p-3 font-mono text-xs text-cyan-300">{enrollment.sample_daemon_config}</pre>
    </div>
  {/if}

  {#if showCreate}
    <form onsubmit={createNode} class="kestrel-card grid grid-cols-1 gap-4 rounded-xl p-5 md:grid-cols-3">
      <div>
        <label class="mb-1 block text-xs text-slate-300" for="node-name">Nom du nœud</label>
        <input id="node-name" bind:value={name} required placeholder="VPS-Paris-01" class="w-full rounded-lg border border-slate-700 bg-[#0B0F17] px-3 py-2 text-sm text-white" />
      </div>
      <div>
        <label class="mb-1 block text-xs text-slate-300" for="node-fqdn">Adresse / Domaine</label>
        <input id="node-fqdn" bind:value={fqdn} required placeholder="node1.mondomaine.fr" class="w-full rounded-lg border border-slate-700 bg-[#0B0F17] px-3 py-2 text-sm text-white" />
      </div>
      <div class="grid grid-cols-2 gap-2">
        <div>
          <label class="mb-1 block text-xs text-slate-300" for="node-scheme">Protocole</label>
          <select id="node-scheme" bind:value={scheme} class="w-full rounded-lg border border-slate-700 bg-[#0B0F17] px-3 py-2 text-sm text-white">
            <option value="https">HTTPS</option>
            <option value="http">HTTP</option>
          </select>
        </div>
        <div>
          <label class="mb-1 block text-xs text-slate-300" for="node-port">Port</label>
          <input id="node-port" type="number" bind:value={daemonPort} class="w-full rounded-lg border border-slate-700 bg-[#0B0F17] px-3 py-2 text-sm text-white" />
        </div>
      </div>
      <div>
        <label class="mb-1 block text-xs text-slate-300" for="node-ram">RAM totale (MiB)</label>
        <input id="node-ram" type="number" bind:value={memoryMb} class="w-full rounded-lg border border-slate-700 bg-[#0B0F17] px-3 py-2 text-sm text-white" />
      </div>
      <div>
        <label class="mb-1 block text-xs text-slate-300" for="node-disk">Disque total (MiB)</label>
        <input id="node-disk" type="number" bind:value={diskMb} class="w-full rounded-lg border border-slate-700 bg-[#0B0F17] px-3 py-2 text-sm text-white" />
      </div>
      <div class="flex items-end">
        <button type="submit" class="kestrel-btn-primary w-full rounded-lg py-2 text-sm">
          Enregistrer le nœud
        </button>
      </div>
    </form>
  {/if}

  <div class="grid grid-cols-1 gap-4 md:grid-cols-2">
    {#each nodes as node (node.id)}
      <div class="kestrel-card rounded-xl p-5">
        <div class="flex items-start justify-between">
          <div>
            <div class="flex items-center gap-2">
              <span
                class="h-2.5 w-2.5 rounded-full {node.status === 'online'
                  ? 'bg-emerald-400 shadow-[0_0_8px_#34d399]'
                  : node.status === 'degraded'
                    ? 'bg-amber-400'
                    : 'bg-red-500'}"
              ></span>
              <h3 class="font-semibold text-white">{node.name}</h3>
            </div>
            <p class="mt-1 font-mono text-xs text-slate-400">
              {node.scheme}://{node.fqdn}:{node.daemon_port}
            </p>
          </div>
          <span class="rounded-full bg-slate-800 px-2.5 py-0.5 text-[11px] uppercase text-slate-300">
            {node.status}
          </span>
        </div>

        <div class="mt-4 flex items-center justify-between border-t border-slate-800 pt-3 text-xs text-slate-400">
          <span>RAM: {node.memory_mb} MiB · Disque: {node.disk_mb} MiB</span>
          <div class="flex gap-2">
            <button
              onclick={() => (allocNodeId = allocNodeId === node.id ? null : node.id)}
              class="rounded bg-[#F97316]/15 px-2.5 py-1 text-[#F97316] hover:bg-[#F97316]/25"
            >
              + Ports
            </button>
            <button
              onclick={() => pingNode(node.id)}
              class="rounded bg-[#06B6D4]/15 px-2.5 py-1 text-[#06B6D4] hover:bg-[#06B6D4]/25"
            >
              Vérifier
            </button>
            <button
              onclick={() => removeNode(node.id)}
              class="rounded bg-red-500/15 px-2.5 py-1 text-red-400 hover:bg-red-500/25"
            >
              Supprimer
            </button>
          </div>
        </div>

        {#if allocNodeId === node.id}
          <form
            onsubmit={(e) => addPortRange(e, node.id)}
            class="mt-3 grid grid-cols-4 gap-2 border-t border-slate-800 pt-3"
          >
            <input bind:value={allocIp} placeholder="IP" class="rounded bg-[#0B0F17] border border-slate-700 px-2 py-1 text-xs text-white" />
            <input type="number" bind:value={allocStart} placeholder="Début" class="rounded bg-[#0B0F17] border border-slate-700 px-2 py-1 text-xs text-white" />
            <input type="number" bind:value={allocEnd} placeholder="Fin" class="rounded bg-[#0B0F17] border border-slate-700 px-2 py-1 text-xs text-white" />
            <button type="submit" class="kestrel-btn-primary rounded py-1 text-xs">Ajouter</button>
          </form>
        {/if}
      </div>
    {:else}
      <div class="kestrel-card col-span-full rounded-xl p-8 text-center text-sm text-slate-400">
        Aucun nœud connecté pour le moment. Cliquez sur <strong>+ Ajouter un nœud</strong> pour relier un VPS.
      </div>
    {/each}
  </div>
</div>
