# Schéma

catégories :
C1 matière 
C2 cours 
C3 chapitre 
C4 notion

degré :
X.Y
up to 9.9

donnée :
texte
images
audio ?
3D ?

structure :
markdown

bdd :

table matières 
- id
- cours

table cours
- id
- matière 
- degré
- cours parents
- cours enfants
- chapitres

table chapitres
- id 
- cours
- chapitres parents
- chapitres enfants
- notions

table notion
- id
- chapitre
- rang

table contenu
- id
- notion
- langue
- markdown
- statut

table attribution
- contenu
- source

table source
- id
- titre
- auteur
- url
- licence