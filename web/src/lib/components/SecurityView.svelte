<script lang="ts">
  import { api, type TotpSetupResponse, type UserPublic } from '../api';

  interface Props {
    user: UserPublic;
    onUserUpdated: (user: UserPublic) => void;
  }

  let { user, onUserUpdated }: Props = $props();

  let setupData = $state<TotpSetupResponse | null>(null);
  let code = $state('');
  let message = $state('');
  let error = $state('');

  async function startSetup() {
    error = '';
    message = '';
    try {
      setupData = await api.setup2fa();
    } catch (err) {
      error = err instanceof Error ? err.message : String(err);
    }
  }

  async function enable2fa(e: Event) {
    e.preventDefault();
    error = '';
    try {
      await api.enable2fa(code);
      onUserUpdated({ ...user, totp_enabled: true });
      setupData = null;
      code = '';
      message = 'Double authentification (2FA) activée avec succès.';
    } catch (err) {
      error = err instanceof Error ? err.message : String(err);
    }
  }

  async function disable2fa(e: Event) {
    e.preventDefault();
    error = '';
    try {
      await api.disable2fa(code);
      onUserUpdated({ ...user, totp_enabled: false });
      code = '';
      message = 'Double authentification (2FA) désactivée.';
    } catch (err) {
      error = err instanceof Error ? err.message : String(err);
    }
  }
</script>

<div class="max-w-xl space-y-6">
  <div>
    <h2 class="text-xl font-bold text-white">Sécurité du compte</h2>
    <p class="text-xs text-slate-400">
      Protégez votre accès Kestrel Core avec la double authentification TOTP (Google Authenticator, Authy, 1Password...).
    </p>
  </div>

  {#if message}
    <div class="rounded-lg border border-emerald-500/30 bg-emerald-500/10 px-4 py-2.5 text-xs text-emerald-300">
      {message}
    </div>
  {/if}
  {#if error}
    <div class="rounded-lg border border-red-500/30 bg-red-500/10 px-4 py-2.5 text-xs text-red-300">
      {error}
    </div>
  {/if}

  <div class="kestrel-card rounded-xl p-6 space-y-4">
    <div class="flex items-center justify-between">
      <div>
        <h3 class="text-sm font-semibold text-white">Double authentification (2FA)</h3>
        <p class="text-xs text-slate-400">Compte : {user.username} ({user.email})</p>
      </div>
      <span
        class="rounded-full px-3 py-1 text-xs font-semibold {user.totp_enabled
          ? 'bg-emerald-500/15 text-emerald-400'
          : 'bg-slate-800 text-slate-400'}"
      >
        {user.totp_enabled ? 'Activée' : 'Désactivée'}
      </span>
    </div>

    {#if !user.totp_enabled}
      {#if !setupData}
        <button onclick={startSetup} class="kestrel-btn-primary rounded-lg px-4 py-2 text-xs">
          Configurer la 2FA
        </button>
      {:else}
        <div class="space-y-3 rounded-lg border border-slate-800 bg-[#0B0F17] p-4">
          <p class="text-xs text-slate-300">
            Ajoutez cette clé secrète dans votre application d'authentification :
          </p>
          <div class="rounded bg-slate-900 px-3 py-2 font-mono text-sm tracking-wider text-[#06B6D4]">
            {setupData.secret_base32}
          </div>
          <p class="break-all font-mono text-[11px] text-slate-500">{setupData.otpauth_url}</p>
          <form onsubmit={enable2fa} class="flex gap-2 pt-2">
            <input
              bind:value={code}
              required
              maxlength="6"
              placeholder="Code à 6 chiffres"
              class="flex-1 rounded-lg border border-slate-700 bg-slate-950 px-3 py-2 font-mono text-sm text-white"
            />
            <button type="submit" class="kestrel-btn-primary rounded-lg px-4 py-2 text-xs">
              Activer
            </button>
          </form>
        </div>
      {/if}
    {:else}
      <form onsubmit={disable2fa} class="flex gap-2 pt-2">
        <input
          bind:value={code}
          required
          maxlength="6"
          placeholder="Code 2FA actuel pour désactiver"
          class="flex-1 rounded-lg border border-slate-700 bg-[#0B0F17] px-3 py-2 font-mono text-sm text-white"
        />
        <button
          type="submit"
          class="rounded-lg border border-red-500/40 bg-red-500/15 px-4 py-2 text-xs font-semibold text-red-400 hover:bg-red-500/25"
        >
          Désactiver la 2FA
        </button>
      </form>
    {/if}
  </div>
</div>
