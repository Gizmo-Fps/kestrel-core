<script lang="ts">
  import { onMount } from 'svelte';
  import { api, type PublicStatusResponse } from '../api';

  interface Props {
    onBack?: () => void;
  }

  let { onBack }: Props = $props();

  let data = $state<PublicStatusResponse | null>(null);
  let error = $state('');

  onMount(async () => {
    try {
      data = await api.publicStatus();
    } catch (err) {
      error = err instanceof Error ? err.message : String(err);
    }
  });
</script>

<div class="mx-auto max-w-4xl space-y-6 p-6">
  <div class="kestrel-hero rounded-2xl p-6">
    <div class="flex flex-wrap items-center justify-between gap-4">
      <div class="flex items-center gap-4">
        <img src="/logo.jpg" alt="Kestrel Core" class="h-14 w-14 rounded-2xl border border-[#F97316]/50" />
        <div>
          <div class="text-xs font-bold uppercase tracking-widest text-[#06B6D4]">Statut Public en Direct</div>
          <h1 class="text-2xl font-extrabold text-white">
            KESTREL <span class="text-[#F97316]">CORE</span>
          </h1>
        </div>
      </div>
      {#if onBack}
        <button onclick={onBack} class="rounded-xl border border-slate-700 bg-slate-900/80 px-4 py-2 text-xs text-slate-200 hover:text-white">
          ← Retour au Dashboard
        </button>
      {/if}
    </div>
    <div class="kestrel-gradient-bar mt-5 h-1 w-full rounded-full opacity-80"></div>
  </div>

  {#if error}
    <div class="rounded-xl border border-[#F97316]/40 bg-[#F97316]/15 p-4 text-xs text-orange-200">{error}</div>
  {:else if !data}
    <div class="py-12 text-center text-xs text-slate-400">Chargement du statut en temps réel...</div>
  {:else}
    <div class="grid grid-cols-1 gap-4 sm:grid-cols-2">
      <div class="kestrel-card-cyan rounded-2xl p-5">
        <div class="text-xs font-bold uppercase text-[#06B6D4]">Nœuds en ligne</div>
        <div class="mt-2 text-3xl font-black text-white">
          {data.nodes_online} <span class="text-base font-normal text-slate-400">/ {data.nodes_total}</span>
        </div>
      </div>
      <div class="kestrel-card-orange rounded-2xl p-5">
        <div class="text-xs font-bold uppercase text-[#F97316]">Serveurs actifs</div>
        <div class="mt-2 text-3xl font-black text-white">
          {data.servers_online} <span class="text-base font-normal text-slate-400">/ {data.servers_total}</span>
        </div>
      </div>
    </div>

    <div class="kestrel-card overflow-hidden rounded-2xl">
      <div class="border-b border-slate-800 px-5 py-4 text-sm font-bold text-white">
        Serveurs de la communauté
      </div>
      <div class="divide-y divide-slate-800/80">
        {#each data.servers as srv (srv.id)}
          <div class="flex items-center justify-between px-5 py-3.5 text-xs">
            <div>
              <div class="font-bold text-white">{srv.name}</div>
              <div class="text-slate-400">Nœud : {srv.node_name}</div>
            </div>
            <span
              class="rounded-full px-3 py-1 text-[11px] font-bold uppercase {srv.state === 'running'
                ? 'bg-[#06B6D4]/20 text-[#06B6D4] border border-[#06B6D4]/40'
                : 'bg-slate-800 text-slate-400'}"
            >
              {srv.state}
            </span>
          </div>
        {:else}
          <div class="p-8 text-center text-xs text-slate-500">Aucun serveur public pour le moment.</div>
        {/each}
      </div>
    </div>
  {/if}
</div>
