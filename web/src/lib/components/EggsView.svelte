<script lang="ts">
  import { onMount } from 'svelte';
  import { api, type CatalogEggItem, type EggTemplate } from '../api';

  interface Props {
    eggs: EggTemplate[];
    onRefresh: () => void;
  }

  let { eggs, onRefresh }: Props = $props();

  let showImport = $state(false);
  let jsonText = $state('');
  let catalog = $state<CatalogEggItem[]>([]);
  let feedback = $state('');
  let error = $state('');

  onMount(async () => {
    try {
      catalog = await api.eggCatalog();
    } catch {
      // ignore
    }
  });

  async function installFromCatalog(slug: string) {
    error = '';
    feedback = '';
    try {
      const created = await api.installCatalogEgg(slug);
      feedback = `Modèle « ${created.name} » installé depuis le catalogue !`;
      onRefresh();
    } catch (err) {
      error = err instanceof Error ? err.message : String(err);
    }
  }

  async function importEgg(e: Event) {
    e.preventDefault();
    error = '';
    feedback = '';
    try {
      const parsed = JSON.parse(jsonText);
      const created = await api.importEggJson(parsed);
      feedback = `Modèle « ${created.name} » importé avec succès !`;
      jsonText = '';
      showImport = false;
      onRefresh();
    } catch (err) {
      error = err instanceof Error ? err.message : String(err);
    }
  }

  async function handleFileUpload(e: Event) {
    const input = e.target as HTMLInputElement;
    const file = input.files?.[0];
    if (!file) return;
    jsonText = await file.text();
  }

  async function removeEgg(id: string) {
    try {
      await api.deleteEgg(id);
      onRefresh();
    } catch (err) {
      error = err instanceof Error ? err.message : String(err);
    }
  }
</script>

<div class="space-y-6">
  <div class="flex flex-wrap items-center justify-between gap-4">
    <div>
      <h2 class="text-xl font-bold text-white">Modèles & Eggs</h2>
      <p class="text-xs text-slate-400">
        Déployez des jeux et services en un clic ou importez directement vos fichiers <strong>Egg JSON</strong> communautaires (format Pterodactyl).
      </p>
    </div>
    <button
      onclick={() => (showImport = !showImport)}
      class="kestrel-btn-primary rounded-lg px-4 py-2 text-xs"
    >
      + Importer un Egg JSON
    </button>
  </div>

  {#if feedback}
    <div class="rounded-lg border border-emerald-500/30 bg-emerald-500/10 px-4 py-2.5 text-xs text-emerald-300">
      {feedback}
    </div>
  {/if}
  {#if error}
    <div class="rounded-lg border border-red-500/30 bg-red-500/10 px-4 py-2.5 text-xs text-red-300">
      {error}
    </div>
  {/if}

  {#if showImport}
    <form onsubmit={importEgg} class="kestrel-card space-y-3 rounded-xl p-5">
      <div class="flex items-center justify-between">
        <span class="text-sm font-semibold text-[#06B6D4]">Importer un Egg Pterodactyl (.json)</span>
        <input
          type="file"
          accept=".json,application/json"
          onchange={handleFileUpload}
          class="text-xs text-slate-400 file:mr-3 file:rounded-lg file:border-0 file:bg-slate-800 file:px-3 file:py-1.5 file:text-xs file:text-white"
        />
      </div>
      <textarea
        bind:value={jsonText}
        rows="8"
        required
        placeholder="Collez ici le contenu JSON d'un Egg (PTDL_v1 / PTDL_v2) ou sélectionnez un fichier .json ci-dessus..."
        class="w-full rounded-lg border border-slate-700 bg-[#080B12] p-3 font-mono text-xs text-slate-200 focus:border-[#06B6D4] focus:outline-none"
      ></textarea>
      <div class="flex justify-end gap-2">
        <button
          type="button"
          onclick={() => (showImport = false)}
          class="rounded-lg border border-slate-700 px-4 py-2 text-xs text-slate-300"
        >
          Annuler
        </button>
        <button type="submit" class="kestrel-btn-primary rounded-lg px-4 py-2 text-xs">
          Importer le modèle
        </button>
      </div>
    </form>
  {/if}

  <div class="grid grid-cols-1 gap-4 md:grid-cols-2 xl:grid-cols-3">
    {#each eggs as egg (egg.id)}
      <div class="kestrel-card flex flex-col justify-between rounded-xl p-5">
        <div>
          <div class="flex items-start justify-between gap-2">
            <h3 class="font-semibold text-white">{egg.name}</h3>
            <span class="rounded bg-[#06B6D4]/15 px-2 py-0.5 text-[10px] text-[#06B6D4]">
              {egg.variables.length} var{egg.variables.length > 1 ? 's' : ''}
            </span>
          </div>
          <p class="mt-1 text-xs text-slate-400">{egg.description || 'Aucune description.'}</p>
          <div class="mt-3 rounded bg-[#080B12] px-2.5 py-1.5 font-mono text-[11px] text-orange-300 truncate">
            {egg.docker_image}
          </div>
        </div>

        <div class="mt-4 flex items-center justify-between border-t border-slate-800 pt-3 text-[11px] text-slate-500">
          <span>Par {egg.author}</span>
          <button
            onclick={() => removeEgg(egg.id)}
            class="text-red-400 hover:underline"
          >
            Supprimer
          </button>
        </div>
      </div>
    {/each}
  </div>

  {#if catalog.length > 0}
    <div class="pt-4 space-y-3">
      <div>
        <h3 class="text-base font-bold text-white">Catalogue Communautaire (1-Clic)</h3>
        <p class="text-xs text-slate-400">Installez instantanément des modèles prêts à l'emploi sans télécharger de JSON.</p>
      </div>
      <div class="grid grid-cols-1 gap-4 md:grid-cols-2 xl:grid-cols-3">
        {#each catalog as item (item.slug)}
          <div class="kestrel-card-dual flex flex-col justify-between rounded-xl p-4">
            <div>
              <div class="flex items-center justify-between">
                <h4 class="text-sm font-bold text-white">{item.name}</h4>
                <span class="rounded bg-[#06B6D4]/20 px-2 py-0.5 text-[10px] font-bold text-[#06B6D4]">{item.category}</span>
              </div>
              <p class="mt-1 text-xs text-slate-300">{item.description}</p>
            </div>
            <div class="mt-3 flex items-center justify-between border-t border-slate-800/80 pt-3">
              <span class="font-mono text-[10px] text-slate-400 truncate max-w-[180px]">{item.docker_image}</span>
              <button
                onclick={() => installFromCatalog(item.slug)}
                class="kestrel-btn-cyan rounded-lg px-3 py-1 text-[11px]"
              >
                + Installer
              </button>
            </div>
          </div>
        {/each}
      </div>
    </div>
  {/if}
</div>
