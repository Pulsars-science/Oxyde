# Oxyde

Service en Rust qui exécute du code non fiable dans une machine jetable et
isolée, puis rend un verdict. Premier usage : corriger des exercices
d'algorithmique écrits dans l'éditeur d'un site web.

**Statut : conception. Aucun code pour l'instant.** Ce document décrit la cible.

Voir [CONTRIBUTING.md](CONTRIBUTING.md) pour les branches et les contributions.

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
