# ÉTAPE 3 — La réification (arguments structurés)

**Objectif :** une arête peut pointer vers **une assertion**, pas seulement une notion.
Les propositions enchâssées cessent de s'échapper comme des faits. C'est presque gratuit
si B2.2 est bien fait (l'événement est déjà un nœud).

**Couvre :** famille D entière (croyance, rapport, complétive, relative, récursion).

**Exercice de l'étape :** *« Scientists believe that the earth is
warming »* → `scientists →believe→ [earth → warm]`, et `earth → warm` **n'est PAS** un
fait autonome. Puis *« I think that she knows that he lied »* → trois niveaux emboîtés.

## B3.1 — Une cible peut être un événement

**Ce que c'est :** autoriser une arête à pointer vers un **id d'événement** au lieu d'un
id de notion. Comme les deux vivent dans le même espace d'ids (D8), c'est déjà
mécaniquement possible — cette brique le rend **explicite et lisible**.

**Pourquoi :** `believe` a pour patient non pas une chose mais un fait entier
(`earth → warm`). L'arête `scientists →agent→ believe` et `believe →patient→ e(earth
warm)`.

**Dépend de :** B2.2.

**Ce qu'elle stocke :** rien de neuf — un `u32` cible qui se trouve être un événement. Ce
qu'il faut : savoir **distinguer** à la lecture si une cible est une notion ou un
événement (un drapeau par nœud, ou une plage d'ids réservée aux événements).

**Ce qu'elle expose :** lire une arête et savoir si sa cible est une notion ou une
assertion ; suivre la cible-assertion pour lire son contenu.

**Validation :**
- ingérer la phrase `believe` → `earth → warm` est **sous** `believe`, atteignable
  seulement en suivant `believe →patient→`.
- une requête « la terre se réchauffe-t-elle ? » ne trouve `earth → warm` **que** comme
  argument d'une croyance, pas comme fait de premier niveau.

**Piège :** c'est **le** test qui sépare un graphe de savoir sérieux d'un tas de faits.
Si `earth → warm` fuit comme fait autonome, le graphe affirme une croyance comme une
vérité. Teste explicitement l'absence.

**Specs & cours :** SPECS-A-CADRER D1 point 2 (réification native) ; SPECS-GLOBALES
catalogue D1–D2 ; cours `05-triplets-et-reification`.

## B3.2 — La récursion sans limite

**Ce que c'est :** un événement-argument peut lui-même contenir un événement-argument,
sans profondeur fixée. `think → [she → know → [he → lie]]` (D5).

**Pourquoi :** le langage est récursif ; une limite de profondeur codée en dur casse à la
première phrase plus profonde. La structure (id pointant vers id) est déjà récursive —
il faut juste ne poser **aucune** borne.

**Dépend de :** B3.1.

**Validation :** *« I think that she knows that he lied »* → trois niveaux ; lire le
niveau 1 (`think`) permet de descendre au niveau 2 (`know`) puis au niveau 3 (`lie`).
Aucun niveau ne fuit vers le premier plan.

**Piège :** attention aux cycles (une assertion qui se contient). Décide : interdits, ou
détectés au parcours. Teste le cas.

**Specs & cours :** SPECS-GLOBALES catalogue D5 ; SPEC-ARCHITECTURE 2.4.

## B3.3 — Les détours (ramifications)

**Ce que c'est :** un chemin n'est pas linéaire ; des nœuds **qualifient** un nœud du
chemin sans prolonger l'action. *« The cat eats the blue mouse »* → ligne principale
`cat → eat → mouse`, détour `mouse →attribut→ blue` (SPEC-ARCHITECTURE 2.4.4, catalogue
B2/D4).

**Pourquoi :** aplatir `blue` sur la ligne principale ferait croire que `blue` participe
à l'action. Le détour précise sans contaminer.

**Dépend de :** B2.1.

**Ce qu'elle stocke :** une arête de qualification comme une autre (rôle `attribut`,
`qualifie`), mais lue comme **branche**, pas comme suite.

**Validation :** ingérer la phrase de la souris bleue → `blue` est atteignable depuis
`mouse` mais **pas** sur la ligne `cat → eat → mouse`. La reconstitution (étape 5)
distingue ligne et détour.

**Piège :** un détour reste un chemin, pas un autre type d'objet (2.4.4). Ne crée pas de
structure spéciale — c'est une arête, lue différemment.

**Specs & cours :** SPECS-GLOBALES catalogue B2, D4 ; SPEC-ARCHITECTURE 2.4.4.

---

