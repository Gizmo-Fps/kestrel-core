<script lang="ts">
  import { onDestroy, onMount } from 'svelte';
  import type { Server, UserPublic } from '../api';

  export interface CommandAction {
    id: string;
    label: string;
    category: string;
    accent: 'orange' | 'cyan';
    run: () => void;
  }

  interface Props {
    open: boolean;
    user: UserPublic;
    servers: Server[];
    onClose: () => void;
    onSelectServer: (s: Server) => void;
    onNavigate: (dest: 'servers' | 'mesh' | 'status' | 'profile' | 'admin' | 'nodes' | 'eggs' | 'integrations') => void;
  }

  let { open, user, servers, onClose, onSelectServer, onNavigate }: Props = $props();

  let query = $state('');
  let activeIndex = $state(0);
  let inputEl: HTMLInputElement | undefined = $state();

  const actions = $derived.by<CommandAction[]>(() => {
    const base: CommandAction[] = [
      {
        id: 'nav-servers',
        label: 'Aller vers Mes Serveurs',
        category: 'Navigation',
        accent: 'orange',
        run: () => onNavigate('servers'),
      },
      {
        id: 'nav-mesh',
        label: 'Ouvrir Kestrel Mesh (Carte interactive du cluster)',
        category: 'Innovation',
        accent: 'cyan',
        run: () => onNavigate('mesh'),
      },
      {
        id: 'nav-status',
        label: 'Aperçu de la Page Publique /status',
        category: 'Communauté',
        accent: 'cyan',
        run: () => onNavigate('status'),
      },
      {
        id: 'nav-profile',
        label: 'Mon Profil (Logo, Mot de passe, 2FA, Clés API)',
        category: 'Compte',
        accent: 'orange',
        run: () => onNavigate('profile'),
      },
    ];

    if (user.role === 'admin') {
      base.push(
        {
          id: 'nav-admin',
          label: 'Ouvrir le Côté Admin (Cluster & Utilisateurs)',
          category: 'Admin',
          accent: 'orange',
          run: () => onNavigate('admin'),
        },
        {
          id: 'nav-nodes',
          label: 'Gérer les Nœuds Multi-VPS',
          category: 'Admin',
          accent: 'cyan',
          run: () => onNavigate('nodes'),
        },
        {
          id: 'nav-eggs',
          label: 'Modèles / Catalogue Eggs (1-Clic)',
          category: 'Admin',
          accent: 'orange',
          run: () => onNavigate('eggs'),
        },
        {
          id: 'nav-integrations',
          label: 'Cloud S3, Webhooks Discord/Telegram & Audit',
          category: 'Admin',
          accent: 'cyan',
          run: () => onNavigate('integrations'),
        }
      );
    }

    for (const s of servers) {
      base.push({
        id: `srv-${s.id}`,
        label: `Console & Gestion · ${s.name}`,
        category: 'Serveur',
        accent: 'orange',
        run: () => onSelectServer(s),
      });
    }

    const q = query.trim().toLowerCase();
    if (!q) return base;
    return base.filter(
      (a) => a.label.toLowerCase().includes(q) || a.category.toLowerCase().includes(q)
    );
  });

  function execute(action: CommandAction) {
    action.run();
    query = '';
    onClose();
  }

  function handleKeydown(e: KeyboardEvent) {
    if (!open) return;
    if (e.key === 'Escape') {
      e.preventDefault();
      onClose();
    } else if (e.key === 'ArrowDown') {
      e.preventDefault();
      activeIndex = (activeIndex + 1) % Math.max(1, actions.length);
    } else if (e.key === 'ArrowUp') {
      e.preventDefault();
      activeIndex = (activeIndex - 1 + Math.max(1, actions.length)) % Math.max(1, actions.length);
    } else if (e.key === 'Enter' && actions[activeIndex]) {
      e.preventDefault();
      execute(actions[activeIndex]);
    }
  }

  $effect(() => {
    if (open) {
      activeIndex = 0;
      setTimeout(() => inputEl?.focus(), 10);
    }
  });

  onMount(() => window.addEventListener('keydown', handleKeydown));
  onDestroy(() => window.removeEventListener('keydown', handleKeydown));
</script>

{#if open}
  <div
    class="fixed inset-0 z-50 flex items-start justify-center bg-black/70 p-4 pt-24 backdrop-blur-sm"
    role="dialog"
    aria-modal="true"
  >
    <div class="kestrel-card w-full max-w-xl overflow-hidden rounded-2xl border-[#F97316]/45 shadow-2xl">
      <div class="flex items-center gap-3 border-b border-slate-800 px-4 py-3.5">
        <span class="rounded bg-[#F97316]/20 px-2 py-0.5 font-mono text-[11px] font-bold text-[#F97316]">
          ⌘K
        </span>
        <input
          bind:this={inputEl}
          bind:value={query}
          placeholder="Tapez une commande, un serveur ou une page..."
          class="flex-1 bg-transparent text-sm text-white placeholder-slate-500 focus:outline-none"
        />
        <button onclick={onClose} class="font-mono text-[11px] text-slate-500 hover:text-white">
          ESC
        </button>
      </div>

      <div class="max-h-80 overflow-y-auto p-2">
        {#each actions as action, idx (action.id)}
          <button
            onclick={() => execute(action)}
            onmouseenter={() => (activeIndex = idx)}
            class="flex w-full items-center justify-between rounded-xl px-3.5 py-2.5 text-left text-xs transition {idx ===
            activeIndex
              ? action.accent === 'orange'
                ? 'bg-[#F97316]/20 text-white border border-[#F97316]/40'
                : 'bg-[#06B6D4]/20 text-white border border-[#06B6D4]/40'
              : 'text-slate-300 border border-transparent'}"
          >
            <span class="font-semibold">{action.label}</span>
            <span
              class="rounded px-2 py-0.5 text-[10px] font-bold uppercase {action.accent === 'orange'
                ? 'bg-[#F97316]/15 text-[#F97316]'
                : 'bg-[#06B6D4]/15 text-[#06B6D4]'}"
            >
              {action.category}
            </span>
          </button>
        {:else}
          <div class="py-8 text-center text-xs text-slate-500">Aucun résultat.</div>
        {/each}
      </div>
    </div>
  </div>
{/if}
