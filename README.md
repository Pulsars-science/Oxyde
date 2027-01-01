# Oxyde

Service en Rust qui exécute du code non fiable dans une machine jetable et
isolée, puis rend un verdict. Premier usage : corriger des exercices
d'algorithmique écrits dans l'éditeur d'un site web.

**Statut : prototype.** Le correcteur exécute du Python dans de vraies microVM
Firecracker, en ligne de commande. **Ne pas l'ouvrir au public pour l'instant** :
ce qui manque est listé dans [HANDOFF.md](HANDOFF.md).

Voir [CONTRIBUTING.md](CONTRIBUTING.md) pour les branches et les contributions.

## Essayer

Il faut un hôte Linux x86_64 avec accès à `/dev/kvm`, ainsi que `bwrap`, `cargo`,
`curl` et `mkfs.ext4`. Aucun droit root n'est nécessaire.

```bash
./images/build.sh
cargo run -p oxyde-judge -- images/out < examples/somme.json
```

## Est-ce faisable ?

Oui. C'est le principe des juges en ligne (Codeforces, LeetCode, Judge0), et
Linux fournit les briques nécessaires. Deux points à garder en tête :

- **Aucune isolation n'est parfaite.** On empile donc plusieurs barrières, pour
  qu'une faille isolée ne suffise pas à atteindre le site.
- **On n'écrit pas la sandbox soi-même.** Oxyde orchestre un outil d'isolation
  éprouvé. Notre code Rust gère l'API, la file d'attente, les limites et le verdict.

## Fonctionnement

```
Navigateur ──code──▶ Backend du site ──JSON──▶ Oxyde ──code + entrée──▶ Machine
                     (ajoute les tests)          ▲                      (jetable)
                                                 └──sortie du programme────┘
                                          compare avec la réponse attendue
```

1. L'utilisateur envoie son code au backend du site.
2. Le backend y ajoute les limites et les tests, puis appelle Oxyde. Le
   navigateur ne parle jamais directement à Oxyde.
3. Oxyde compile si besoin, **dans une machine isolée** : un compilateur qui lit
   du code hostile est lui aussi une cible.
4. Chaque test s'exécute dans une machine neuve, qui reçoit seulement le
   programme et l'entrée du test.
5. Oxyde récupère la sortie, détruit la machine, compare et renvoie le verdict.

**Règle centrale : la réponse attendue n'entre jamais dans la machine.** Sinon,
le code testé pourrait la lire et l'afficher. Pour la même raison, le verdict est
calculé à l'extérieur, jamais par un script qui tourne à côté du code testé.

## Organisation du dépôt

Un seul dépôt, un noyau commun et un programme par usage :

```
crates/
├── oxyde-core/         limites, contrat de la sandbox, résultat d'une exécution
├── oxyde-guest/        programme de démarrage des machines et protocole
├── oxyde-firecracker/  sandbox reposant sur des microVM
├── oxyde-judge/        correction d'exercices d'algorithmique
└── oxyde-lab/          machines vulnérables pour l'entraînement (plus tard)
images/                 construction des fichiers des machines
examples/               demandes de correction prêtes à l'emploi
```

Le noyau est la partie la plus sensible : le partager évite de corriger deux fois
la même faille. Les programmes restent des services distincts, chacun avec son
utilisateur système et ses droits.

Les tests privés, les flags, les solutions et la configuration des serveurs ne
vont **jamais** dans ce dépôt.

## Format des échanges (proposition)

Requête, `POST /v1/runs` :

```json
{
  "language": "python",
  "source": "a, b = map(int, input().split())\nprint(a + b)",
  "limits": {
    "cpu_ms": 1000,
    "wall_ms": 3000,
    "memory_mb": 128,
    "processes": 16,
    "output_kb": 64
  },
  "tests": [
    { "id": "exemple", "stdin": "2 3\n", "expected": "5\n", "public": true },
    { "id": "negatifs", "stdin": "-4 1\n", "expected": "-3\n", "public": false }
  ]
}
```

Réponse :

```json
{
  "verdict": "wrong_answer",
  "tests": [
    { "id": "exemple", "verdict": "accepted", "cpu_ms": 14, "stdout": "5\n" },
    { "id": "negatifs", "verdict": "wrong_answer", "cpu_ms": 13 }
  ]
}
```

- Verdicts : `accepted`, `wrong_answer`, `compile_error`, `runtime_error`,
  `time_limit`, `memory_limit`, `output_limit`, `internal_error`.
- La sortie d'un test privé n'est pas renvoyée : le programme pourrait y recopier
  l'entrée secrète.
- Oxyde impose ses propres plafonds, même si la requête demande davantage.
- La comparaison ignore par défaut les espaces en fin de ligne et les sauts de
  ligne finaux.

## Sécurité

### Menaces et réponses

| Le code essaie de… | Réponse |
|---|---|
| Lire les fichiers du serveur | Racine dédiée en lecture seule, petit `/tmp` en mémoire |
| Voler des secrets | Environnement vidé, aucun descripteur de fichier hérité |
| Contacter le site, la base ou Internet | Aucune interface réseau dans la machine |
| Boucler sans fin ou dormir | Limites de temps CPU **et** de temps réel |
| Saturer la mémoire ou créer des processus à l'infini | Limites cgroups v2 (`memory`, `pids`) |
| Produire des gigaoctets de sortie | Lecture bornée, puis arrêt |
| Laisser un processus derrière lui | Destruction de tout le cgroup |
| Attaquer le noyau | Noyau propre à chaque VM, utilisateur sans privilèges, `no_new_privs` |
| Influencer l'exécution suivante | Machine neuve à chaque test |

### Protéger aussi le serveur autour

- Oxyde tourne dans un service distinct, avec son propre utilisateur, sans accès
  aux secrets ni à la base du site.
- L'API écoute sur un socket Unix ou un réseau privé, jamais sur Internet.
- Le site limite le nombre de soumissions par utilisateur ; Oxyde limite la
  taille des requêtes, le nombre de machines simultanées et la file d'attente.
- Dans l'idéal, Oxyde vit sur une VM ou un serveur séparé du site : si tout le
  reste cède, le site n'est pas sur la même machine.

### Choix de l'isolation

| Option | Isolation | Contraintes |
|---|---|---|
| Conteneur Docker seul | Noyau partagé | Réglages par défaut insuffisants ici ; accès au démon Docker très sensible |
| **nsjail** | Noyau partagé, surface réduite par seccomp | Léger, fonctionne sans KVM |
| gVisor | Noyau applicatif intermédiaire | Surcoût sur les appels système |
| **Firecracker** | MicroVM avec son propre noyau | Exige `/dev/kvm` ; images et noyau à maintenir |

**Recommandation : Firecracker si le serveur donne accès à KVM, sinon nsjail.**
Firecracker offre une barrière nettement plus forte et servira aussi au lab, ce
qui laisse un seul moteur à maintenir. nsjail reste la solution de repli pour la
correction d'algorithmes, mais ne convient pas au lab. Un trait Rust `Sandbox`
sépare l'isolation du reste du code, pour changer sans tout réécrire.

## Étapes

Chaque étape se termine par un critère vérifiable.

1. ✅ **Cadrage** (ce document). Fini quand le format JSON, le premier langage et
   l'isolation sont validés.
2. ✅ **Cœur sans isolation.** Types, comparaison, verdicts, avec une fausse
   sandbox qui n'exécute rien. Fini quand chaque verdict est testé.
3. ✅ **Première vraie sandbox, un seul langage.** Firecracker, ou nsjail sans KVM. Outil en ligne de commande qui lit le
   JSON et rend le verdict. Fini quand l'exemple ci-dessus fonctionne.
4. ✅ **Tests d'attaque.** Un programme hostile par ligne du tableau des menaces,
   lancé en CI. Fini quand tous sont bloqués et que l'hôte reste sain.
5. **Service HTTP.** API, file d'attente, plafonds, journaux. Fini quand une
   rafale de requêtes est absorbée ou refusée proprement.
6. **Branchement au site.** Déploiement systemd, appel depuis le backend,
   affichage du résultat. **Pas d'ouverture au public avant l'étape 4 réussie.**
7. **Renforcement.** Autres langages, relecture de sécurité externe.

### Ensuite : le lab

`oxyde-lab` fournira des machines volontairement vulnérables, à la manière de
TryHackMe ou Root-Me. Il réutilise le noyau et ajoute :

- une VM par joueur, réinitialisable, avec une expiration automatique ;
- un réseau isolé par joueur, accessible par VPN, sans accès à Internet, au
  serveur ni aux autres joueurs ;
- un flag unique par machine.

Un lab ouvert au public doit tourner sur un autre serveur que le site : ses
utilisateurs y obtiennent volontairement les droits root.

## Décisions à prendre

- [ ] Premier langage proposé (implémenté : Python, à confirmer)
- [ ] Serveur cible : KVM disponible ? (`ls -l /dev/kvm`)
- [ ] Oxyde sur le même serveur que le site, ou sur une VM séparée ?
- [ ] Exercices en entrée/sortie standard (implémenté, à confirmer), ou fonction à
      compléter ?
- [ ] Licence : MIT + Apache-2.0 (suggestion), ou AGPL ?
