<script lang="ts">
  import { onMount } from 'svelte';
  import { api, formatBytes, type FileEntry, type SftpDetails } from '../api';

  interface Props {
    serverId: string;
  }

  let { serverId }: Props = $props();

  let currentPath = $state('');
  let entries = $state<FileEntry[]>([]);
  let sftp = $state<SftpDetails | null>(null);
  let loading = $state(false);
  let error = $state('');
  let notice = $state('');

  // Editor modal
  let editingPath = $state<string | null>(null);
  let editingContent = $state('');
  let visualMode = $state(false);
  let saving = $state(false);

  const isKeyValueFile = $derived(
    editingPath !== null &&
      (editingPath.endsWith('.properties') ||
        editingPath.endsWith('.env') ||
        editingPath.endsWith('.cfg'))
  );

  const parsedKvPairs = $derived.by(() => {
    if (!isKeyValueFile) return [];
    return editingContent.split(/\r?\n/).map((line, index) => {
      const trimmed = line.trim();
      if (!trimmed || trimmed.startsWith('#') || !line.includes('=')) {
        return { index, raw: line, isKv: false, key: '', value: '' };
      }
      const eq = line.indexOf('=');
      return {
        index,
        raw: line,
        isKv: true,
        key: line.slice(0, eq).trim(),
        value: line.slice(eq + 1),
      };
    });
  });

  function updateKvLine(index: number, key: string, newVal: string) {
    const lines = editingContent.split(/\r?\n/);
    lines[index] = `${key}=${newVal}`;
    editingContent = lines.join('\n');
  }

  async function handleBinaryUpload(e: Event) {
    const input = e.target as HTMLInputElement;
    const file = input.files?.[0];
    if (!file) return;
    error = '';
    notice = '';
    const full = currentPath ? `${currentPath}/${file.name}` : file.name;
    try {
      await api.uploadBinaryFile(serverId, full, file);
      notice = `Fichier « ${file.name} » envoyé avec succès !`;
      await loadDir(currentPath);
    } catch (err) {
      error = err instanceof Error ? err.message : String(err);
    } finally {
      input.value = '';
    }
  }

  // Quick create inputs
  let newName = $state('');

  const breadcrumbs = $derived(currentPath ? currentPath.split('/').filter(Boolean) : []);

  async function loadDir(path = currentPath) {
    loading = true;
    error = '';
    try {
      entries = await api.listFiles(serverId, path);
      currentPath = path;
    } catch (err) {
      error = err instanceof Error ? err.message : String(err);
    } finally {
      loading = false;
    }
  }

  onMount(async () => {
    await loadDir('');
    try {
      sftp = await api.sftpDetails(serverId);
    } catch {
      // ignore if unavailable
    }
  });

  async function openEntry(entry: FileEntry) {
    if (entry.is_dir) {
      await loadDir(entry.path);
    } else {
      error = '';
      try {
        const res = await api.readFile(serverId, entry.path);
        editingPath = entry.path;
        editingContent = res.content;
      } catch (err) {
        error = err instanceof Error ? err.message : String(err);
      }
    }
  }

  async function saveEditor() {
    if (!editingPath) return;
    saving = true;
    error = '';
    try {
      await api.writeFile(serverId, editingPath, editingContent);
      notice = `Fichier « ${editingPath} » enregistré.`;
      editingPath = null;
      await loadDir(currentPath);
    } catch (err) {
      error = err instanceof Error ? err.message : String(err);
    } finally {
      saving = false;
    }
  }

  async function createFolder() {
    const clean = newName.trim();
    if (!clean) return;
    const full = currentPath ? `${currentPath}/${clean}` : clean;
    try {
      await api.mkdirFile(serverId, full);
      newName = '';
      await loadDir(currentPath);
    } catch (err) {
      error = err instanceof Error ? err.message : String(err);
    }
  }

  async function createEmptyFile() {
    const clean = newName.trim();
    if (!clean) return;
    const full = currentPath ? `${currentPath}/${clean}` : clean;
    try {
      await api.writeFile(serverId, full, '');
      newName = '';
      await loadDir(currentPath);
    } catch (err) {
      error = err instanceof Error ? err.message : String(err);
    }
  }

  async function removeEntry(entry: FileEntry) {
    try {
      await api.deleteFile(serverId, entry.path);
      await loadDir(currentPath);
    } catch (err) {
      error = err instanceof Error ? err.message : String(err);
    }
  }

  async function archiveEntry(entry: FileEntry) {
    try {
      const res = await api.compressFiles(serverId, currentPath, [entry.path]);
      notice = `Archive créée : ${res.archive}`;
      await loadDir(currentPath);
    } catch (err) {
      error = err instanceof Error ? err.message : String(err);
    }
  }

  async function extractEntry(entry: FileEntry) {
    try {
      await api.decompressFile(serverId, entry.path);
      notice = `Archive « ${entry.name} » extraite.`;
      await loadDir(currentPath);
    } catch (err) {
      error = err instanceof Error ? err.message : String(err);
    }
  }

  function isArchive(name: string) {
    const lower = name.toLowerCase();
    return lower.endsWith('.tar.gz') || lower.endsWith('.tgz') || lower.endsWith('.zip');
  }
</script>

<div class="space-y-5">
  {#if sftp}
    <div class="kestrel-card flex flex-wrap items-center justify-between gap-4 rounded-xl p-4">
      <div>
        <div class="text-xs font-semibold uppercase tracking-wider text-[#06B6D4]">
          Accès SFTP dédié
        </div>
        <div class="mt-1 font-mono text-xs text-slate-300">
          {sftp.sftp_url}
        </div>
      </div>
      <div class="flex flex-wrap gap-3 font-mono text-xs text-slate-400">
        <span>Hôte : <strong class="text-white">{sftp.host}:{sftp.port}</strong></span>
        <span>Utilisateur : <strong class="text-[#F97316]">{sftp.username}</strong></span>
      </div>
    </div>
  {/if}

  {#if notice}
    <div class="rounded-lg border border-emerald-500/30 bg-emerald-500/10 px-4 py-2 text-xs text-emerald-300">
      {notice}
    </div>
  {/if}
  {#if error}
    <div class="rounded-lg border border-red-500/30 bg-red-500/10 px-4 py-2 text-xs text-red-300">
      {error}
    </div>
  {/if}

  {#if editingPath !== null}
    <div class="kestrel-card overflow-hidden rounded-xl">
      <div class="flex items-center justify-between border-b border-slate-800 px-4 py-3">
        <span class="font-mono text-xs text-[#06B6D4]">{editingPath}</span>
        <div class="flex gap-2">
          {#if isKeyValueFile}
            <button
              onclick={() => (visualMode = !visualMode)}
              class="rounded-lg border border-[#06B6D4]/40 bg-[#06B6D4]/15 px-3 py-1.5 text-xs text-[#06B6D4]"
            >
              {visualMode ? 'Mode Texte Brut' : 'Éditeur Visuel'}
            </button>
          {/if}
          <button
            onclick={() => (editingPath = null)}
            class="rounded-lg border border-slate-700 px-3 py-1.5 text-xs text-slate-300 hover:text-white"
          >
            Annuler
          </button>
          <button
            onclick={saveEditor}
            disabled={saving}
            class="kestrel-btn-primary rounded-lg px-4 py-1.5 text-xs"
          >
            {saving ? 'Enregistrement...' : 'Enregistrer'}
          </button>
        </div>
      </div>
      {#if visualMode && isKeyValueFile}
        <div class="max-h-[420px] space-y-2.5 overflow-y-auto bg-[#080B12] p-4">
          {#each parsedKvPairs as row}
            {#if row.isKv}
              <div class="grid grid-cols-1 items-center gap-2 sm:grid-cols-3">
                <span class="font-mono text-xs text-[#F97316]">{row.key}</span>
                <input
                  value={row.value}
                  oninput={(e) => updateKvLine(row.index, row.key, (e.target as HTMLInputElement).value)}
                  class="sm:col-span-2 rounded-lg border border-slate-700 bg-[#0B0F17] px-3 py-1.5 font-mono text-xs text-white focus:border-[#06B6D4] focus:outline-none"
                />
              </div>
            {/if}
          {/each}
        </div>
      {:else}
        <textarea
          bind:value={editingContent}
          rows="18"
          class="w-full bg-[#080B12] p-4 font-mono text-xs text-slate-100 focus:outline-none"
        ></textarea>
      {/if}
    </div>
  {:else}
    <!-- Toolbar & Breadcrumbs -->
    <div class="kestrel-card rounded-xl p-4 space-y-3">
      <div class="flex flex-wrap items-center justify-between gap-3">
        <div class="flex items-center gap-1.5 font-mono text-xs text-slate-400">
          <button onclick={() => loadDir('')} class="text-[#06B6D4] hover:underline">/home/container</button>
          {#each breadcrumbs as part, idx}
            <span>/</span>
            <button
              onclick={() => loadDir(breadcrumbs.slice(0, idx + 1).join('/'))}
              class="text-slate-200 hover:text-[#F97316]"
            >
              {part}
            </button>
          {/each}
        </div>

        <div class="flex flex-wrap items-center gap-2">
          <input
            bind:value={newName}
            placeholder="nom-fichier-ou-dossier"
            class="rounded-lg border border-slate-700 bg-[#0B0F17] px-3 py-1.5 text-xs text-white"
          />
          <button
            onclick={createEmptyFile}
            class="rounded-lg border border-slate-700 bg-slate-900 px-3 py-1.5 text-xs text-slate-200 hover:border-[#06B6D4]"
          >
            + Fichier
          </button>
          <button
            onclick={createFolder}
            class="rounded-lg border border-slate-700 bg-slate-900 px-3 py-1.5 text-xs text-slate-200 hover:border-[#F97316]"
          >
            + Dossier
          </button>
          <label class="cursor-pointer rounded-lg bg-[#06B6D4]/20 px-3 py-1.5 text-xs font-semibold text-[#06B6D4] hover:bg-[#06B6D4]/30">
            ↑ Envoyer un fichier
            <input type="file" onchange={handleBinaryUpload} class="hidden" />
          </label>
        </div>
      </div>

      <div class="divide-y divide-slate-800/80 border-t border-slate-800">
        {#if loading}
          <div class="py-8 text-center text-xs text-slate-400">Chargement des fichiers...</div>
        {:else}
          {#each entries as entry (entry.path)}
            <div class="flex items-center justify-between py-2.5 text-xs">
              <button
                onclick={() => openEntry(entry)}
                class="flex items-center gap-2.5 text-left hover:text-[#F97316]"
              >
                <span class="font-mono text-[11px] {entry.is_dir ? 'text-[#F97316]' : 'text-[#06B6D4]'}">
                  {entry.is_dir ? '[DIR]' : '[FILE]'}
                </span>
                <span class="font-medium text-slate-100">{entry.name}</span>
              </button>

              <div class="flex items-center gap-3">
                <span class="font-mono text-slate-500">
                  {entry.is_dir ? '—' : formatBytes(entry.size)}
                </span>
                {#if !entry.is_dir && isArchive(entry.name)}
                  <button
                    onclick={() => extractEntry(entry)}
                    class="rounded bg-[#06B6D4]/15 px-2 py-1 text-[#06B6D4] hover:bg-[#06B6D4]/25"
                  >
                    Extraire
                  </button>
                {:else}
                  <button
                    onclick={() => archiveEntry(entry)}
                    class="rounded bg-slate-800 px-2 py-1 text-slate-300 hover:text-white"
                  >
                    Archiver
                  </button>
                {/if}
                <button
                  onclick={() => removeEntry(entry)}
                  class="rounded bg-red-500/15 px-2 py-1 text-red-400 hover:bg-red-500/25"
                >
                  Supprimer
                </button>
              </div>
            </div>
          {:else}
            <div class="py-8 text-center text-xs text-slate-500">Dossier vide.</div>
          {/each}
        {/if}
      </div>
    </div>
  {/if}
</div>
