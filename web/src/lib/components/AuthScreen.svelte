<script lang="ts">
  import { onMount } from 'svelte';
  import { api, setStoredToken, type UserPublic } from '../api';

  interface Props {
    onAuthenticated: (user: UserPublic) => void;
  }

  let { onAuthenticated }: Props = $props();

  let needsSetup = $state(false);
  let mode = $state<'login' | 'register'>('login');
  let username = $state('');
  let email = $state('');
  let password = $state('');
  let totpCode = $state('');
  let require2fa = $state(false);
  let error = $state('');
  let loading = $state(false);

  onMount(async () => {
    try {
      const status = await api.setupStatus();
      needsSetup = status.needs_setup;
      if (needsSetup) mode = 'register';
    } catch {
      // ignore if backend not started yet
    }
  });

  async function submit(e: Event) {
    e.preventDefault();
    error = '';
    loading = true;
    try {
      if (mode === 'register') {
        const res = await api.register({ username, email, password });
        setStoredToken(res.token);
        onAuthenticated(res.user);
      } else {
        const res = await api.login({
          username,
          password,
          totp_code: require2fa ? totpCode : undefined,
        });
        setStoredToken(res.token);
        onAuthenticated(res.user);
      }
    } catch (err) {
      const msg = err instanceof Error ? err.message : String(err);
      if (msg === '2FA_REQUIRED') {
        require2fa = true;
        error = 'Code de double authentification (2FA) requis.';
      } else {
        error = msg;
      }
    } finally {
      loading = false;
    }
  }
</script>

<div class="flex min-h-screen items-center justify-center p-4">
  <div class="kestrel-card w-full max-w-md rounded-2xl p-8 shadow-2xl">
    <div class="mb-6 flex flex-col items-center text-center">
      <img
        src="/logo.jpg"
        alt="Kestrel Core"
        class="mb-3 h-16 w-16 rounded-2xl border border-[#F97316]/30 shadow-lg shadow-[#F97316]/10"
      />
      <h1 class="text-2xl font-bold tracking-tight text-white">
        KESTREL <span class="text-[#F97316]">CORE</span>
      </h1>
      <p class="mt-1 text-xs text-slate-400">
        {#if needsSetup}
          Configuration initiale — créez votre compte administrateur
        {:else if mode === 'register'}
          Créer un compte utilisateur
        {:else}
          Connexion sécurisée au tableau de bord
        {/if}
      </p>
    </div>

    {#if error}
      <div
        class="mb-4 rounded-lg border border-red-500/30 bg-red-500/10 px-3.5 py-2.5 text-xs text-red-300"
      >
        {error}
      </div>
    {/if}

    <form onsubmit={submit} class="space-y-4">
      <div>
        <label class="mb-1 block text-xs font-medium text-slate-300" for="username">
          Nom d'utilisateur
        </label>
        <input
          id="username"
          bind:value={username}
          required
          class="w-full rounded-lg border border-slate-700/80 bg-[#0B0F17] px-3.5 py-2.5 text-sm text-white focus:border-[#F97316] focus:outline-none"
          placeholder="admin"
        />
      </div>

      {#if mode === 'register'}
        <div>
          <label class="mb-1 block text-xs font-medium text-slate-300" for="email">
            Adresse e-mail
          </label>
          <input
            id="email"
            type="email"
            bind:value={email}
            required
            class="w-full rounded-lg border border-slate-700/80 bg-[#0B0F17] px-3.5 py-2.5 text-sm text-white focus:border-[#F97316] focus:outline-none"
            placeholder="admin@kestrel.local"
          />
        </div>
      {/if}

      <div>
        <label class="mb-1 block text-xs font-medium text-slate-300" for="password">
          Mot de passe
        </label>
        <input
          id="password"
          type="password"
          bind:value={password}
          required
          minlength="8"
          class="w-full rounded-lg border border-slate-700/80 bg-[#0B0F17] px-3.5 py-2.5 text-sm text-white focus:border-[#F97316] focus:outline-none"
          placeholder="••••••••"
        />
      </div>

      {#if require2fa && mode === 'login'}
        <div>
          <label class="mb-1 block text-xs font-medium text-[#06B6D4]" for="totp">
            Code 2FA (6 chiffres)
          </label>
          <input
            id="totp"
            bind:value={totpCode}
            required
            maxlength="6"
            class="w-full rounded-lg border border-[#06B6D4]/60 bg-[#0B0F17] px-3.5 py-2.5 font-mono text-center text-base tracking-[0.4em] text-white focus:border-[#06B6D4] focus:outline-none"
            placeholder="123456"
          />
        </div>
      {/if}

      <button
        type="submit"
        disabled={loading}
        class="kestrel-btn-primary w-full rounded-lg py-2.5 text-sm disabled:opacity-50"
      >
        {loading
          ? 'Chargement...'
          : mode === 'register'
            ? needsSetup
              ? 'Initialiser Kestrel Core'
              : "S'inscrire"
            : 'Se connecter'}
      </button>
    </form>

    {#if !needsSetup}
      <div class="mt-5 text-center text-xs text-slate-400">
        {#if mode === 'login'}
          Pas encore de compte ?
          <button
            onclick={() => {
              mode = 'register';
              error = '';
            }}
            class="text-[#06B6D4] hover:underline"
          >
            Créer un compte
          </button>
        {:else}
          Déjà inscrit ?
          <button
            onclick={() => {
              mode = 'login';
              error = '';
            }}
            class="text-[#06B6D4] hover:underline"
          >
            Se connecter
          </button>
        {/if}
      </div>
    {/if}
  </div>
</div>
