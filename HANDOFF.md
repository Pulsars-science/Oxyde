# Reprise du projet

État du projet et travail restant, pour toute personne ou tout agent IA qui le
reprend sans contexte. **À mettre à jour à chaque étape terminée.**
Dernière mise à jour : 2027-01-01.

À lire d'abord : [README.md](README.md) (but, menaces, format JSON, étapes), puis
[CONTRIBUTING.md](CONTRIBUTING.md) (branches) et `images/README.md` (images).

## En bref

- **But 1, en cours :** `oxyde-judge` corrige des exercices d'algorithmique. Un
  site envoie un JSON, Oxyde exécute le code dans une machine jetable et rend un
  verdict.
- **But 2, plus tard :** `oxyde-lab` fournira des machines volontairement
  vulnérables, à la manière de TryHackMe ou Root-Me.
- **Fait :** étapes 1 à 4. Du Python tourne dans de vraies microVM Firecracker,
  depuis la ligne de commande. Les attaques connues sont rejouées en CI.
- **Historique détaillé :** pull requests #1 (étape 2) et #2 (étape 3).
- **Prochaine étape :** étape 5, service HTTP.
- **Pas prêt pour le public**, voir « Avant la production ».

## Règles de travail

Demandées par le propriétaire du projet :

- Aucune ligne `Co-Authored-By` dans les commits.
- Beaucoup de petits commits, avec un message détaillé qui explique le pourquoi.
- Branches et pull requests selon `CONTRIBUTING.md`, jamais de push direct sur
  `main` ou `develop`.
- Squash vers `develop`, règle conservée par le propriétaire. Lister les commits
  de la branche dans le message du squash, pour garder leur détail.
- Réponses en français. Dans le dépôt : documentation et commentaires en
  français, messages de commit en anglais, comme dans `CONTRIBUTING.md`.

Avant chaque commit :

```bash
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo test -p oxyde-firecracker -- --ignored   # demande KVM et images/out
```

Relancer `./images/build.sh` après toute modification de `oxyde-guest` ou de
`oxyde-core` : sinon, les tests utilisent l'ancien programme de démarrage.

## Invariants de sécurité

À ne jamais casser. Les tests indiqués les surveillent en partie.

1. **La réponse attendue n'entre jamais dans la machine.** Les signatures du trait
   `Sandbox` n'en parlent pas. Test : `the_expected_answer_never_reaches_the_sandbox`.
2. **Le verdict est calculé sur l'hôte**, jamais dans la machine.
3. **Les sorties d'un test privé ne sont jamais renvoyées**, `stderr` compris.
   Test : `private_outputs_are_never_reported`.
4. **Une machine neuve par test**, détruite ensuite.
   Test : `nothing_survives_from_one_run_to_the_next`.
5. **Tout ce qui vient de la machine est hostile**, y compris le disque de
   résultat : tailles vérifiées avant allocation (`protocol::decode`).
6. **Une panne d'Oxyde donne `internal_error`**, jamais une faute de
   l'utilisateur. Sa cause va dans les journaux, pas dans la réponse.
7. **Le code Rust reste sans `unsafe`** (interdit dans `Cargo.toml`).
8. **Rien de secret dans le dépôt** : tests privés, flags, solutions, configuration
   de serveur.

## Ce qui existe

| Élément | Rôle |
|---|---|
| `crates/oxyde-core` | `Limits`, `Program`, `Execution`, trait `Sandbox` |
| `crates/oxyde-guest/src/protocol.rs` | Messages hôte ↔ machine, sur disques |
| `crates/oxyde-guest/src/bin/oxyde-init.rs` | Premier processus de la machine (PID 1) |
| `crates/oxyde-firecracker` | Implémentation de `Sandbox`, une microVM par exécution |
| `crates/oxyde-judge/src/policy.rs` | Plafonds du serveur et refus des demandes invalides |
| `crates/oxyde-judge/src/judge.rs` | Enchaînement d'une correction |
| `crates/oxyde-judge/src/main.rs` | Ligne de commande |
| `images/build.sh` | Télécharge Firecracker et le noyau, construit le système invité |
| `examples/somme.json` | Demande d'exemple |
| `crates/oxyde-firecracker/tests/machine.rs` | Attaques dans de vraies machines |
| `crates/oxyde-firecracker/tests/hostile_guest.rs` | Hôte face à une machine compromise, sans KVM |
| `.github/workflows/ci.yml` | Vérifications et attaques sur chaque pull request |

### Déroulement d'une exécution

1. L'hôte crée un dossier temporaire privé avec trois fichiers : `config`
   (Firecracker), `job` (programme, entrée, limites) et `result` (vide, taille fixe).
2. Firecracker démarre avec trois disques : système (`vda`) et tâche (`vdb`) en
   lecture seule, résultat (`vdc`). Aucune interface réseau.
3. `oxyde-init` monte `/proc`, `/cgroup`, `/work` et `/tmp`, lit la tâche, crée le
   cgroup, lance Python une fois à vide, puis se relance avec l'argument `exec`.
4. Cette seconde instance entre dans le cgroup, devient `nobody`, active
   `no_new_privs` et cède la place à Python.
5. `oxyde-init` surveille temps et sorties, tue tout le cgroup, écrit le résultat
   et redémarre, ce qui éteint la machine.
6. L'hôte lit le résultat. Si la machine dépasse le temps réel accordé de plus de
   5 s, il la tue et signale une panne.

### Choix techniques et raisons

- **Firecracker plutôt que nsjail** : noyau séparé, et moteur réutilisable par le
  lab. nsjail reste le repli si le serveur n'a pas KVM ; il faudrait alors écrire
  une seconde implémentation de `Sandbox`.
- **Disques plutôt que vsock ou réseau** : aucun canal interactif avec du code
  hostile, et une taille de résultat bornée d'office.
- **Console série désactivée** : la machine pourrait remplir la sortie de l'hôte.
  Pour déboguer un démarrage, remplacer `8250.nr_uarts=0` par `console=ttyS0`
  dans `BOOT_ARGS` et afficher la sortie de Firecracker.
- **Python lancé une fois à vide** (`warm_up`) : sinon ses fichiers sont comptés
  dans la mémoire du programme, et une mémoire pleine finit en `time_limit`.
- **`overcommit_memory=1`** : sinon une allocation énorme donne `runtime_error` au
  lieu de `memory_limit`.
- **Espaces utilisateur et `io_uring` désactivés** (`harden_kernel`) : sources
  fréquentes de failles du noyau, inutiles à un exercice.
- **cgroups montés dans `/cgroup`** : évite de monter `/sys`, donc de l'exposer.

Mesures sur la machine de développement : environ 0,3 s pour les deux tests de
`examples/somme.json`, démarrage des VM compris. Sur un runner GitHub, où la
virtualisation est imbriquée, remplir 512 Mo coûte de 1,5 à 4,9 s de CPU au lieu
de 0,1 s. Un VPS risque le même effet : mesurer avant de fixer les limites.

## Reste à faire

### Étape 4 : tests d'attaque et CI (faite)

Toute nouvelle protection doit arriver avec l'attaque qui la justifie, dans
`machine.rs` ou `hostile_guest.rs`. Améliorations possibles, non bloquantes :

- [ ] Rendre les deux jobs de CI obligatoires dans les règles de `main` et
      `develop` (réglage GitHub, réservé au propriétaire).
- [ ] Mettre en cache les téléchargements de `images/build.sh`.
- [ ] Tester une charge élevée, avec plus de machines que de cœurs. À faire avec
      la file d'attente de l'étape 5.

### Étape 5 : service HTTP

- [ ] `POST /v1/runs`, sur un socket Unix ou un réseau privé, jamais sur Internet.
- [ ] Taille maximale du corps de la requête (la CLI s'arrête à 16 Mio).
- [ ] Nombre maximal de machines simultanées et file d'attente bornée ; répondre
      « occupé » au-delà.
- [ ] **Durée maximale d'une demande entière.** Les tests s'exécutent l'un après
      l'autre : avec les plafonds par défaut (100 tests, 10 s chacun), une seule
      demande peut occuper une machine plus d'un quart d'heure.
- [ ] Annulation si le client se déconnecte.
- [ ] Journaux : consigner `Report::incident`, jamais le code ni les tests privés.
- [ ] Rendre `Policy` configurable (valeurs par défaut dans `policy.rs`).

### Étape 6 : branchement au site

- [ ] Vérifier KVM sur le serveur : `ls -l /dev/kvm`. **Jamais vérifié à ce jour.**
- [ ] Unité systemd, utilisateur dédié, aucun accès aux secrets ni à la base du site.
- [ ] Appel depuis le backend. Le navigateur ne parle jamais à Oxyde.
- [ ] Limite de soumissions par utilisateur, côté site.

### Avant la production

- [ ] **Lancer Firecracker avec son `jailer`** (chroot, utilisateur dédié, cgroup,
      espace réseau vide). Aujourd'hui, il a les droits de l'utilisateur qui lance
      Oxyde.
- [ ] **Limiter mémoire et processeur de Firecracker sur l'hôte.** Les limites
      actuelles s'appliquent seulement dans la machine.
- [ ] **Construire notre propre noyau invité**, minimal et suivi. Celui utilisé
      vient de la CI de Firecracker et peut disparaître de son stockage.
- [ ] Suivre la page `docs/prod-host-setup.md` du projet Firecracker.
- [ ] Figer les paquets Alpine : `python3` suit la branche 3.25, donc deux
      constructions peuvent différer.
- [ ] Ajouter `SECURITY.md` et une licence.
- [ ] Faire relire la sécurité par une personne extérieure.

### Étape 7 et suite

- [ ] Autres langages. Pour un langage compilé, `Sandbox::build` devra compiler
      **dans une machine**. `Build::Failed` et `compile_error` existent déjà.
- [ ] Erreur de syntaxe Python : donne aujourd'hui `runtime_error`. Choisir si elle
      doit devenir `compile_error`.
- [ ] ARM : `images/build.sh` ne gère que x86_64.
- [ ] `oxyde-lab` : besoins décrits dans le README. Demande une VM longue durée et
      un réseau isolé par joueur, que `Sandbox` ne couvre pas : prévoir un autre
      contrat dans `oxyde-core`. Autre serveur que le site s'il est public.

## Questions ouvertes pour le propriétaire

1. Le serveur a-t-il KVM ?
2. Oxyde sera-t-il sur le même serveur que le site, ou sur une VM séparée ?
   Même serveur envisagé ; une machine séparée est plus sûre.
3. Licence : MIT + Apache-2.0 (suggestion) ou AGPL ? Le projet sera open source.
4. Python et les exercices en entrée/sortie standard conviennent-ils ? Implémentés
   comme suggérés, jamais confirmés.
5. Le lab sera-t-il personnel ou ouvert à d'autres ?
