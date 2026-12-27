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
