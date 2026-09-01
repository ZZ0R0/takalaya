# ÉTAPE 6 — (supprimée)

> **Étape supprimée le 30 août 2026.** Le fichier est conservé pour que la numérotation
> `00` → `10` reste stable ; il ne contient plus de brique. **Ne rien coder ici.**

**Ce qu'elle prévoyait :** une colonne `hauteur` sur chaque nœud, des schémas
`[animal] →eat→ [food]` induits depuis les instances, des liens `is-a` / `couvre`, et une
navigation monter/descendre pour raisonner.

**Pourquoi c'est parti :** `../../docs/SPEC-ARCHITECTURE.md` 2.8 — l'analogie avec les
couches d'un transformer ne tient pas ; l'induction de schémas est l'IA symbolique dont
la limite est connue ; la généralisation existe déjà par proximité.

**Où c'est allé :**
- les schémas sont **lus** dans le corpus (`fight →decided_by→ weight`) — des liens
  ordinaires, étape 2 ;
- l'abstraction est le curseur `k` de `Closest` — étape 5, B5.1 ;
- les règles générales sont la **table des motifs** — étape 5, B5.3 ;
- `is_a` est le rôle ordinaire produit par la copule (A4), sans statut spécial.

**La porte laissée ouverte :** une généralisation validée par un humain peut être
**matérialisée** comme un nœud ordinaire avec ses liens (densification à l'usage,
SPEC 5.4). Aucun type nouveau : `event()` + `accumulate_role`.
