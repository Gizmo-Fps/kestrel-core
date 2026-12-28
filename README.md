<p align="center">
  <img src="./assets/banner.jpg" alt="Kestrel Core Banner" width="100%" />
</p>

<p align="center">
  <img src="./assets/logo.jpg" alt="Kestrel Core Logo" width="88" />
</p>

<h1 align="center">Kestrel Core</h1>

<p align="center">
  <strong>Un panneau de gestion de serveurs nouvelle génération — 100 % sur mesure, ultra-optimisé et sécurisé.</strong>
</p>

<p align="center">
  <img src="https://img.shields.io/badge/Statut-v1.0%20Compl%C3%A8te-F97316?style=for-the-badge" alt="Statut" />
  <img src="https://img.shields.io/badge/Mode-Multi--N%C5%93uds-06B6D4?style=for-the-badge" alt="Multi-Nœuds" />
  <img src="https://img.shields.io/badge/Usage-Perso%20%26%20Communautaire-0B0F17?style=for-the-badge" alt="Usage" />
</p>

---

## Qu'est-ce que Kestrel Core ?

**Kestrel Core** est un tableau de bord de gestion de serveurs de jeux et d'applications conçu de zéro pour offrir une alternative moderne, rapide et extrêmement légère aux panneaux traditionnels comme Pterodactyl.

Pensé aussi bien pour un **usage personnel** que pour les **communautés**, Kestrel Core permet de piloter facilement un ou plusieurs serveurs depuis une interface unique, fluide et sombre, sans sacrifier les performances des machines qui les hébergent.

### Ce qui distingue Kestrel Core

- **Ultra-léger et réactif** : conçu pour consommer un minimum de ressources et rester fluide même sur des petits VPS.
- **Architecture Multi-Nœuds** : connectez plusieurs machines (VPS, serveurs dédiés, machines locales) à un seul panneau centralisé grâce à son agent dédié (*Kestrel Daemon*).
- **Temps réel sans latence** : console en direct ultra-fluide et suivi instantané de l'utilisation CPU, mémoire, disque et réseau.
- **Sécurité par conception** : isolation stricte de chaque serveur, communications chiffrées entre le panneau et les nœuds, et contrôle d'accès fin.
- **Pensé pour la communauté** : compatibilité intégrée avec les modèles de serveurs communautaires (Eggs) et installation de mods/plugins en un clic.
- **Expérience unique** : palette de commandes `Ctrl + K`, carte interactive du cluster (**Kestrel Mesh**), diagnostic automatique de crashs (**Kestrel Doctor**) et vitrine publique (`/status`).

---

## Fonctionnalités principales

- Gestion centralisée multi-nœuds (VPS, serveurs dédiés, machines locales)
- Contrôle complet des serveurs (démarrer, arrêter, redémarrer, forcer l'arrêt) et migration entre nœuds
- Console interactive en temps réel et graphiques de performances en direct
- **Kestrel Mesh** : carte topologique interactive de votre infrastructure
- **Kestrel Doctor** : détection intelligente des crashs avec correction en un clic
- **Kestrel Command (`Ctrl + K`)** : navigation et actions instantanées au clavier
- Gestionnaire de fichiers complet (éditeur visuel `.properties`/`.env`, upload/download, archives, SFTP)
- Installation de **Mods & Plugins** (Modrinth) et **Catalogue d'Eggs** en un clic
- Sauvegardes locales & Cloud S3, restauration rapide et tâches planifiées
- Profils personnalisés (logo/avatar, 2FA, clés API), sous-utilisateurs, **Guest Links** temporaires et espace Administration dédié
- Alertes **Discord / Telegram**, vitrine publique (`/status`), mode **Auto-Sleep** et application mobile (PWA)

---

## Feuille de route & États d'avancement

**Légende des états :** `🟢 Terminé` · `🟡 En cours` · `⚪ À venir`

### Phase 0 — Identité & Fondations
| Étape | État |
| :--- | :---: |
| Définition du concept et du nom (**Kestrel Core**) | 🟢 Terminé |
| Création de l'identité visuelle (logo, bannière et charte graphique) | 🟢 Terminé |
| Mise en place du dépôt public et de la feuille de route | 🟢 Terminé |

### Phase 1 — Cœur & Gestion des Nœuds
| Étape | État |
| :--- | :---: |
| Liaison sécurisée entre le panneau et les nœuds (multi-VPS) | 🟢 Terminé |
| Cycle de vie des serveurs (création, démarrage, arrêt, redémarrage) | 🟢 Terminé |
| Isolation stricte et gestion des limites de ressources (CPU, RAM, disque) | 🟢 Terminé |

### Phase 2 — Tableau de Bord & Temps Réel
| Étape | État |
| :--- | :---: |
| Interface web principale aux couleurs de Kestrel Core | 🟢 Terminé |
| Console interactive en temps réel | 🟢 Terminé |
| Suivi en direct des performances (CPU, RAM, réseau, stockage) | 🟢 Terminé |
| Comptes utilisateurs et authentification sécurisée (dont double authentification) | 🟢 Terminé |

### Phase 3 — Fichiers & Modèles de Serveurs
| Étape | État |
| :--- | :---: |
| Gestionnaire de fichiers intégré (navigation, édition, archives, transferts) | 🟢 Terminé |
| Accès SFTP dédié pour chaque serveur | 🟢 Terminé |
| Système de modèles de jeux et import de configurations communautaires | 🟢 Terminé |

### Phase 4 — Administration & Communauté
| Étape | État |
| :--- | :---: |
| Gestion des sous-utilisateurs et rôles personnalisés | 🟢 Terminé |
| Sauvegardes automatiques et restauration en un clic | 🟢 Terminé |
| Planificateur de tâches (redémarrages, commandes, sauvegardes) | 🟢 Terminé |
| Gestion complète des allocations réseau (IP & ports) | 🟢 Terminé |

### Phase 5 — Polissage, Sécurité & Version 1.0
| Étape | État |
| :--- | :---: |
| Audit de sécurité complet, protection anti-SSRF, rate-limiting, journaux d'audit et en-têtes de sécurité | 🟢 Terminé |
| Envoi/téléchargement de fichiers binaires et contrôle d'accès RBAC complet | 🟢 Terminé |
| Installation rapide simplifiée pour le panneau et les nœuds | 🟢 Terminé |
| Publication officielle de la **v1.0** | 🟢 Terminé |

### Phase 6 — Écosystème Gaming & 1-Clic
| Étape | État |
| :--- | :---: |
| Gestionnaire intégré de Mods & Plugins (Modrinth en 1 clic) | 🟢 Terminé |
| Catalogue intégré d'Eggs communautaires (jeux & services prêts à l'emploi) | 🟢 Terminé |
| Éditeur visuel de fichiers de configuration (`.properties`, `.env`) | 🟢 Terminé |

### Phase 7 — Cloud, Haute Disponibilité & Alertes
| Étape | État |
| :--- | :---: |
| Sauvegardes Cloud externes compatibles S3 (R2, B2, MinIO, AWS) | 🟢 Terminé |
| Migration de serveurs entre nœuds (VPS → VPS) | 🟢 Terminé |
| Alertes & Webhooks temps réel (Discord, Telegram, webhooks personnalisés) | 🟢 Terminé |

### Phase 8 — Extensibilité, Connexion Moderne & Mobile
| Étape | État |
| :--- | :---: |
| Clés API personnelles pour l'automatisation et les bots | 🟢 Terminé |
| Connexion externe (OAuth2 Discord / GitHub) | 🟢 Terminé |
| Interface multi-langue (Français / Anglais) et mode application mobile (PWA) | 🟢 Terminé |

### Phase 9 — Innovations Exclusives Kestrel Core
| Étape | État |
| :--- | :---: |
| Palette de commandes universelle (`Ctrl + K`) pour piloter tout le panel au clavier | 🟢 Terminé |
| **Kestrel Mesh** : carte topologique interactive en direct du cluster et des serveurs | 🟢 Terminé |
| **Kestrel Doctor** : diagnostic intelligent des crashs avec correction en un clic | 🟢 Terminé |
| **Guest Links** : partage temporaire et sécurisé d'une console sans créer de compte | 🟢 Terminé |
| **Auto-Sleep & Wake-on-Join** + vitrine publique communautaire (`/status`) | 🟢 Terminé |

### Phase 10 — Fonctionnalités Avancées & Écosystème Communautaire
| Étape | État |
| :--- | :---: |
| **Mode Clone / Staging** : dupliquer un serveur en bac à sable isolé en un clic | 🟢 Terminé |
| **Sous-domaines automatiques** (Cloudflare DNS / SRV) sans exposer IP ni port | 🟢 Terminé |
| **Modération Joueurs en direct** (whitelist, kick, ban et annonces depuis le panel) | 🟢 Terminé |
| **Bot Discord compagnon** connecté aux clés API personnelles | 🟢 Terminé |
| Vérifications automatisées continues à chaque mise à jour | 🟢 Terminé |

---

<p align="center">
  <em>Kestrel Core — Conçu pour la vitesse, la sécurité et la communauté.</em>
</p>
