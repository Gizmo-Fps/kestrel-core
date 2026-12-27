<script lang="ts">
  import { onMount } from 'svelte';
  import { api, type DoctorFinding, type GuestLink } from '../api';

  interface Props {
    serverId: string;
  }

  let { serverId }: Props = $props();

  // Kestrel Doctor
  let logSample = $state('');
  let findings = $state<DoctorFinding[]>([]);
  let analyzed = $state(false);
  let doctorNotice = $state('');
  let doctorError = $state('');

  // Guest Links
  let links = $state<GuestLink[]>([]);
  let linkLabel = $state('Accès console ami');
  let linkMinutes = $state(30);
  let copiedToken = $state<string | null>(null);

  // Auto-Sleep
  let autosleep = $state({ enabled: false, idle_minutes: 15, wake_on_join: true });
  let sleepSaved = $state('');

  async function refresh() {
    try {
      const [gl, sl] = await Promise.all([
        api.listGuestLinks(serverId),
        api.getAutosleep(serverId),
      ]);
      links = gl;
      autosleep = sl;
    } catch {
      // ignore
    }
  }

  onMount(refresh);

  async function runDoctor(e: Event) {
    e.preventDefault();
    doctorNotice = '';
    doctorError = '';
    try {
      const res = await api.doctorAnalyze(serverId, logSample);
      findings = res.findings;
      analyzed = true;
    } catch (err) {
      doctorError = err instanceof Error ? err.message : String(err);
    }
  }

  async function applyFix(action: string) {
    doctorNotice = '';
    doctorError = '';
    try {
      await api.doctorFix(serverId, action);
      doctorNotice = `Correction « ${action} » appliquée automatiquement !`;
    } catch (err) {
      doctorError = err instanceof Error ? err.message : String(err);
    }
  }

  async function createLink(e: Event) {
    e.preventDefault();
    try {
      await api.createGuestLink(serverId, linkLabel, Number(linkMinutes));
      await refresh();
    } catch (err) {
      doctorError = err instanceof Error ? err.message : String(err);
    }
  }

  async function revokeLink(id: string) {
    await api.deleteGuestLink(serverId, id);
    await refresh();
  }

  function copyGuestUrl(token: string) {
    const url = `${window.location.origin}/?guest=${token}`;
    navigator.clipboard?.writeText(url);
    copiedToken = token;
    setTimeout(() => (copiedToken = null), 2000);
  }

  async function saveSleep(e: Event) {
    e.preventDefault();
    sleepSaved = '';
    autosleep = await api.saveAutosleep(serverId, autosleep);
    sleepSaved = 'Configuration Auto-Sleep enregistrée.';
  }
</script>

<div class="space-y-6">
  <!-- Kestrel Doctor -->
  <div class="kestrel-card rounded-2xl p-5 space-y-4">
    <div>
      <h3 class="text-sm font-bold text-[#F97316]">Kestrel Doctor — Diagnostic & Auto-Fix</h3>
      <p class="text-xs text-slate-400">
        Collez un extrait de log d'erreur ou de crash : Kestrel identifie la cause exacte et propose une correction en 1 clic.
      </p>
    </div>

    {#if doctorNotice}
      <div class="rounded-lg border border-[#06B6D4]/40 bg-[#06B6D4]/15 px-3.5 py-2 text-xs text-cyan-200">{doctorNotice}</div>
    {/if}
    {#if doctorError}
      <div class="rounded-lg border border-[#F97316]/40 bg-[#F97316]/15 px-3.5 py-2 text-xs text-orange-200">{doctorError}</div>
    {/if}

    <form onsubmit={runDoctor} class="space-y-3">
      <textarea
        bind:value={logSample}
        rows="4"
        required
        placeholder="Ex: You need to agree to the EULA in order to run the server / java.lang.OutOfMemoryError / Address already in use..."
        class="w-full rounded-xl border border-slate-700 bg-[#080B12] p-3 font-mono text-xs text-slate-200 focus:border-[#F97316] focus:outline-none"
      ></textarea>
      <button type="submit" class="kestrel-btn-primary rounded-xl px-4 py-2 text-xs">
        Analyser le crash
      </button>
    </form>

    {#if analyzed}
      {#if findings.length === 0}
        <div class="rounded-xl border border-[#06B6D4]/30 bg-[#06B6D4]/10 p-3.5 text-xs text-cyan-200">
          Aucun problème critique connu détecté dans cet extrait.
        </div>
      {:else}
        <div class="space-y-2.5">
          {#each findings as f}
            <div class="kestrel-card-orange flex flex-wrap items-center justify-between gap-3 rounded-xl p-4 text-xs">
              <div>
                <div class="font-bold text-white">{f.title} <span class="ml-2 font-mono text-[10px] text-[#F97316]">{f.code}</span></div>
                <p class="mt-1 text-slate-300">{f.explanation}</p>
              </div>
              {#if f.fix_action}
                <button
                  onclick={() => applyFix(f.fix_action!)}
                  class="kestrel-btn-cyan rounded-lg px-3.5 py-2 text-xs"
                >
                  {f.fix_label || 'Corriger en 1 clic'}
                </button>
              {/if}
            </div>
          {/each}
        </div>
      {/if}
    {/if}
  </div>

  <!-- Guest Links -->
  <div class="kestrel-card rounded-2xl p-5 space-y-4">
    <div>
      <h3 class="text-sm font-bold text-[#06B6D4]">Guest Links — Partage temporaire sans compte</h3>
      <p class="text-xs text-slate-400">
        Générez un lien de console en lecture seule qui expire automatiquement pour aider un ami ou un développeur.
      </p>
    </div>

    <form onsubmit={createLink} class="flex flex-wrap gap-2">
      <input bind:value={linkLabel} required placeholder="Libellé" class="flex-1 rounded-lg border border-slate-700 bg-[#0B0F17] px-3 py-2 text-xs text-white" />
      <select bind:value={linkMinutes} class="rounded-lg border border-slate-700 bg-[#0B0F17] px-3 py-2 text-xs text-white">
        <option value={15}>15 min</option>
        <option value={30}>30 min</option>
        <option value={60}>1 heure</option>
        <option value={240}>4 heures</option>
      </select>
      <button type="submit" class="kestrel-btn-cyan rounded-lg px-4 py-2 text-xs">+ Générer le lien</button>
    </form>

    <div class="space-y-2">
      {#each links as l (l.id)}
        <div class="flex flex-wrap items-center justify-between gap-2 rounded-xl bg-[#0B0F17] px-4 py-2.5 text-xs">
          <div>
            <span class="font-semibold text-white">{l.label}</span>
            <span class="ml-2 font-mono text-[11px] text-slate-400">
              Expire : {new Date(l.expires_at).toLocaleTimeString()}
            </span>
          </div>
          <div class="flex gap-2">
            <button onclick={() => copyGuestUrl(l.token)} class="rounded bg-[#06B6D4]/20 px-2.5 py-1 text-[#06B6D4]">
              {copiedToken === l.token ? 'Copié !' : 'Copier le lien'}
            </button>
            <button onclick={() => revokeLink(l.id)} class="rounded bg-slate-800 px-2.5 py-1 text-slate-300">
              Révoquer
            </button>
          </div>
        </div>
      {:else}
        <p class="text-xs text-slate-500">Aucun lien invité actif.</p>
      {/each}
    </div>
  </div>

  <!-- Zero-Waste Auto-Sleep -->
  <form onsubmit={saveSleep} class="kestrel-card rounded-2xl p-5 space-y-4">
    <div class="flex items-center justify-between">
      <div>
        <h3 class="text-sm font-bold text-white">Zero-Waste Auto-Sleep & Wake-on-Join</h3>
        <p class="text-xs text-slate-400">
          Met le serveur en veille lorsqu'il est inactif pour libérer la RAM du VPS et le réveille à la connexion d'un joueur.
        </p>
      </div>
      {#if sleepSaved}
        <span class="text-xs text-[#06B6D4]">{sleepSaved}</span>
      {/if}
    </div>
    <div class="flex flex-wrap items-center gap-5 text-xs text-slate-200">
      <label class="flex items-center gap-2">
        <input type="checkbox" bind:checked={autosleep.enabled} /> Activer l'Auto-Sleep
      </label>
      <label class="flex items-center gap-2">
        <span>Inactivité (min) :</span>
        <input type="number" min="5" max="240" bind:value={autosleep.idle_minutes} class="w-20 rounded-lg border border-slate-700 bg-[#0B0F17] px-2.5 py-1 text-white" />
      </label>
      <label class="flex items-center gap-2">
        <input type="checkbox" bind:checked={autosleep.wake_on_join} /> Réveil automatique (Wake-on-Join)
      </label>
      <button type="submit" class="kestrel-btn-primary ml-auto rounded-lg px-4 py-1.5 text-xs">
        Enregistrer
      </button>
    </div>
  </form>
</div>
