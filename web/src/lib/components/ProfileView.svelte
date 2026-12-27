<script lang="ts">
  import { onMount } from 'svelte';
  import { api, type ApiKeyPublic, type UserPublic } from '../api';
  import SecurityView from './SecurityView.svelte';

  interface Props {
    user: UserPublic;
    onUserUpdated: (user: UserPublic) => void;
  }

  let { user, onUserUpdated }: Props = $props();

  let apiKeys = $state<ApiKeyPublic[]>([]);
  let newKeyName = $state('');
  let createdSecretKey = $state<string | null>(null);

  async function loadKeys() {
    try {
      apiKeys = await api.listApiKeys();
    } catch {
      // ignore
    }
  }

  onMount(loadKeys);

  async function generateKey(e: Event) {
    e.preventDefault();
    if (!newKeyName.trim()) return;
    try {
      const res = await api.createApiKey(newKeyName.trim());
      createdSecretKey = res.secret_key;
      newKeyName = '';
      await loadKeys();
    } catch (err) {
      error = err instanceof Error ? err.message : String(err);
    }
  }

  async function revokeKey(id: string) {
    await api.deleteApiKey(id);
    await loadKeys();
  }

  let username = $state('');
  let avatarUrl = $state('');
  let currentPassword = $state('');
  let newPassword = $state('');
  let confirmPassword = $state('');

  let notice = $state('');
  let error = $state('');
  let savingProfile = $state(false);
  let savingPassword = $state(false);

  $effect(() => {
    username = user.username;
    avatarUrl = user.avatar_url ?? '';
  });

  function handleAvatarFile(e: Event) {
    const input = e.target as HTMLInputElement;
    const file = input.files?.[0];
    if (!file) return;
    if (file.size > 900_000) {
      error = 'Image trop lourde (maximum 900 Ko).';
      return;
    }
    const reader = new FileReader();
    reader.onload = () => {
      if (typeof reader.result === 'string') {
        avatarUrl = reader.result;
      }
    };
    reader.readAsDataURL(file);
  }

  async function saveProfile(e: Event) {
    e.preventDefault();
    notice = '';
    error = '';
    savingProfile = true;
    try {
      const updated = await api.updateProfile({
        username: username.trim(),
        avatar_url: avatarUrl.trim(),
      });
      onUserUpdated(updated);
      notice = 'Profil et logo mis à jour avec succès.';
    } catch (err) {
      error = err instanceof Error ? err.message : String(err);
    } finally {
      savingProfile = false;
    }
  }

  async function savePassword(e: Event) {
    e.preventDefault();
    notice = '';
    error = '';
    if (newPassword !== confirmPassword) {
      error = 'Les deux nouveaux mots de passe ne correspondent pas.';
      return;
    }
    savingPassword = true;
    try {
      await api.changePassword({
        current_password: currentPassword,
        new_password: newPassword,
      });
      currentPassword = '';
      newPassword = '';
      confirmPassword = '';
      notice = 'Mot de passe modifié avec succès.';
    } catch (err) {
      error = err instanceof Error ? err.message : String(err);
    } finally {
      savingPassword = false;
    }
  }
</script>

<div class="max-w-3xl space-y-6">
  <div class="kestrel-hero rounded-2xl p-6">
    <div class="flex flex-wrap items-center gap-4">
      {#if avatarUrl}
        <img
          src={avatarUrl}
          alt={user.username}
          class="h-16 w-16 rounded-2xl border-2 border-[#F97316]/60 object-cover shadow-lg shadow-[#F97316]/25"
        />
      {:else}
        <div class="flex h-16 w-16 items-center justify-center rounded-2xl bg-gradient-to-br from-[#F97316] to-[#EA580C] text-xl font-black uppercase text-white shadow-lg shadow-[#F97316]/30">
          {user.username.slice(0, 2)}
        </div>
      {/if}
      <div>
        <div class="inline-flex items-center gap-2 rounded-full border border-[#06B6D4]/40 bg-[#06B6D4]/15 px-3 py-0.5 text-[10px] font-bold uppercase tracking-wider text-[#06B6D4]">
          Profil Utilisateur · {user.role}
        </div>
        <h2 class="mt-1.5 text-2xl font-extrabold text-white">{user.username}</h2>
        <p class="text-xs text-slate-300">{user.email}</p>
      </div>
    </div>
    <div class="kestrel-gradient-bar mt-5 h-1 w-full rounded-full opacity-80"></div>
  </div>

  {#if notice}
    <div class="rounded-xl border border-[#06B6D4]/40 bg-[#06B6D4]/15 px-4 py-2.5 text-xs text-cyan-200">
      {notice}
    </div>
  {/if}
  {#if error}
    <div class="rounded-xl border border-red-500/40 bg-red-500/15 px-4 py-2.5 text-xs text-red-200">
      {error}
    </div>
  {/if}

  <!-- Identity & Avatar -->
  <form onsubmit={saveProfile} class="kestrel-card rounded-2xl p-6 space-y-5">
    <h3 class="text-sm font-bold text-white">Identité & Logo du profil</h3>

    <div class="grid grid-cols-1 gap-4 md:grid-cols-2">
      <div>
        <label class="mb-1.5 block text-xs font-medium text-slate-300" for="prof-name">
          Nom d'utilisateur
        </label>
        <input
          id="prof-name"
          bind:value={username}
          required
          minlength="3"
          class="w-full rounded-xl border border-slate-700 bg-[#0B0F17] px-3.5 py-2.5 text-sm text-white focus:border-[#F97316] focus:outline-none"
        />
      </div>

      <div>
        <label class="mb-1.5 block text-xs font-medium text-slate-400" for="prof-email">
          Adresse e-mail <span class="text-[#F97316]">(verrouillée)</span>
        </label>
        <input
          id="prof-email"
          value={user.email}
          disabled
          class="w-full cursor-not-allowed rounded-xl border border-slate-800 bg-[#070A11] px-3.5 py-2.5 text-sm text-slate-500"
        />
        <p class="mt-1 text-[11px] text-slate-500">
          Seul un administrateur peut modifier votre adresse e-mail.
        </p>
      </div>
    </div>

    <div class="space-y-2.5">
      <label class="block text-xs font-medium text-slate-300" for="prof-avatar-url">
        Logo / Avatar (fichier image ou URL)
      </label>
      <div class="flex flex-wrap items-center gap-3">
        <input
          type="file"
          accept="image/*"
          onchange={handleAvatarFile}
          class="text-xs text-slate-400 file:mr-3 file:rounded-lg file:border-0 file:bg-[#06B6D4]/20 file:px-3 py-2 file:text-xs file:font-semibold file:text-[#06B6D4] hover:file:bg-[#06B6D4]/30"
        />
        {#if avatarUrl}
          <button
            type="button"
            onclick={() => (avatarUrl = '')}
            class="rounded-lg border border-red-500/40 bg-red-500/15 px-3 py-1.5 text-xs text-red-300 hover:bg-red-500/25"
          >
            Retirer le logo
          </button>
        {/if}
      </div>
      <input
        id="prof-avatar-url"
        bind:value={avatarUrl}
        placeholder="Ou collez une URL d'image (https://...)"
        class="w-full rounded-xl border border-slate-700 bg-[#0B0F17] px-3.5 py-2 text-xs text-slate-200 focus:border-[#06B6D4] focus:outline-none"
      />
    </div>

    <div class="flex justify-end">
      <button
        type="submit"
        disabled={savingProfile}
        class="kestrel-btn-primary rounded-xl px-5 py-2.5 text-xs disabled:opacity-50"
      >
        {savingProfile ? 'Enregistrement...' : 'Enregistrer le profil'}
      </button>
    </div>
  </form>

  <!-- Change Password -->
  <form onsubmit={savePassword} class="kestrel-card rounded-2xl p-6 space-y-4">
    <h3 class="text-sm font-bold text-white">Modifier le mot de passe</h3>
    <div class="grid grid-cols-1 gap-4 md:grid-cols-3">
      <div>
        <label class="mb-1.5 block text-xs text-slate-300" for="cur-pw">Mot de passe actuel</label>
        <input
          id="cur-pw"
          type="password"
          bind:value={currentPassword}
          required
          class="w-full rounded-xl border border-slate-700 bg-[#0B0F17] px-3.5 py-2 text-sm text-white focus:border-[#F97316] focus:outline-none"
        />
      </div>
      <div>
        <label class="mb-1.5 block text-xs text-slate-300" for="new-pw">Nouveau mot de passe</label>
        <input
          id="new-pw"
          type="password"
          bind:value={newPassword}
          required
          minlength="8"
          class="w-full rounded-xl border border-slate-700 bg-[#0B0F17] px-3.5 py-2 text-sm text-white focus:border-[#06B6D4] focus:outline-none"
        />
      </div>
      <div>
        <label class="mb-1.5 block text-xs text-slate-300" for="conf-pw">Confirmer</label>
        <input
          id="conf-pw"
          type="password"
          bind:value={confirmPassword}
          required
          minlength="8"
          class="w-full rounded-xl border border-slate-700 bg-[#0B0F17] px-3.5 py-2 text-sm text-white focus:border-[#06B6D4] focus:outline-none"
        />
      </div>
    </div>
    <div class="flex justify-end">
      <button
        type="submit"
        disabled={savingPassword}
        class="kestrel-btn-cyan rounded-xl px-5 py-2.5 text-xs disabled:opacity-50"
      >
        {savingPassword ? 'Mise à jour...' : 'Changer le mot de passe'}
      </button>
    </div>
  </form>

  <!-- 2FA TOTP Section -->
  <SecurityView {user} {onUserUpdated} />

  <!-- Personal API Keys (Phase 8) -->
  <div class="kestrel-card rounded-2xl p-6 space-y-4">
    <div>
      <h3 class="text-sm font-bold text-white">Clés API personnelles</h3>
      <p class="text-xs text-slate-400">
        Connectez vos bots Discord ou scripts d'automatisation avec un en-tête <code class="text-[#06B6D4]">Authorization: Bearer kc_...</code>.
      </p>
    </div>

    {#if createdSecretKey}
      <div class="rounded-xl border border-[#06B6D4]/50 bg-[#06B6D4]/15 p-3.5 text-xs">
        <div class="font-bold text-[#06B6D4]">Clé créée (copiez-la maintenant, elle ne sera plus affichée) :</div>
        <div class="mt-1.5 break-all rounded bg-[#070A11] p-2 font-mono text-white">{createdSecretKey}</div>
      </div>
    {/if}

    <form onsubmit={generateKey} class="flex gap-2">
      <input
        bind:value={newKeyName}
        required
        placeholder="Ex: Bot Discord Communauté"
        class="flex-1 rounded-xl border border-slate-700 bg-[#0B0F17] px-3.5 py-2 text-xs text-white"
      />
      <button type="submit" class="kestrel-btn-primary rounded-xl px-4 py-2 text-xs">
        + Générer une clé
      </button>
    </form>

    <div class="divide-y divide-slate-800/80">
      {#each apiKeys as k (k.id)}
        <div class="flex items-center justify-between py-2.5 text-xs">
          <div>
            <span class="font-semibold text-white">{k.name}</span>
            <span class="ml-2 font-mono text-slate-400">{k.prefix}…</span>
          </div>
          <button onclick={() => revokeKey(k.id)} class="rounded bg-slate-800 px-2.5 py-1 text-slate-300 hover:text-white">
            Révoquer
          </button>
        </div>
      {:else}
        <p class="py-2 text-xs text-slate-500">Aucune clé API active.</p>
      {/each}
    </div>
  </div>
</div>
