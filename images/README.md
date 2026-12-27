# Images des machines

`build.sh` produit dans `images/out` tout ce qu'il faut pour démarrer une
machine jetable, sans droits root :

| Fichier | Contenu | Origine |
|---|---|---|
| `firecracker` | Moniteur de machines virtuelles | Version officielle, somme vérifiée |
| `vmlinux` | Noyau Linux invité | CI de Firecracker, somme vérifiée |
| `python.ext4` | Alpine, Python 3 et `oxyde-init` | Construit localement |

Dépendances : `bwrap`, `cargo`, `curl`, `mkfs.ext4`, un hôte x86_64 et un accès à
`/dev/kvm`. Relancer le script après toute modification de `oxyde-guest`.

```bash
./images/build.sh
cargo run -p oxyde-judge -- images/out < examples/somme.json
cargo test -p oxyde-firecracker -- --ignored   # démarre de vraies machines
```

## À faire avant la production

- **Lancer Firecracker avec son `jailer`**, ou un confinement équivalent. Pour
  l'instant, il tourne avec les droits de l'utilisateur qui lance Oxyde : une
  faille dans Firecracker lui-même donnerait accès à ses fichiers.
- **Construire notre propre noyau invité.** Celui de la CI de Firecracker est
  prévu pour ses tests, sans garantie de suivi ni de disponibilité.
