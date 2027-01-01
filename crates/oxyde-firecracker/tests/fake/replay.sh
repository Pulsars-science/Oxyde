#!/bin/sh
# Fausse machine : recopie le fichier donné comme « noyau » sur le disque de
# résultat, comme le ferait une machine compromise. Reçoit les mêmes arguments
# que Firecracker et démarre dans le dossier de l'exécution.
kernel=$(/usr/bin/sed 's/.*"kernel_image_path":"\([^"]*\)".*/\1/' config)
exec /usr/bin/cp "$kernel" result
