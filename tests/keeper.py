import os

ROOT = "/share/dev/takalaya"

# Dossiers à ne jamais toucher (venv, git, build, données exclues)
EXCLUDE = {"venv", ".venv", ".git", "target", "__pycache__", "data", "sources"}

created = []

for current, dirs, files in os.walk(ROOT):
    # Élaguer : empêche os.walk de descendre dans les exclus
    dirs[:] = [d for d in dirs if d not in EXCLUDE]

    # Un dossier est "vide" au sens git s'il n'a ni fichier ni sous-dossier gardé
    if not files and not dirs:
        keep = os.path.join(current, ".gitkeep")
        open(keep, "a").close()          # crée le fichier s'il n'existe pas
        created.append(keep)

for p in created:
    print("créé :", p)