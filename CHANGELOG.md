# Changelog

## Jeux rendus en retard

- Une jam peut accepter des jeux après l'heure limite : un jeu rendu ou remplacé après cette heure perd une part de sa note finale dans chaque catégorie (10 % pour la Winter Jam 2026), et rapporte moins d'XP de participation (80 au lieu de 160).
- Les résultats indiquent « rendu en retard » à côté de la note.

## Décembre 2026 — un jury spécial et un vote expliqué

- **Deux résultats par catégorie** : celui du jury spécial et celui des votes.
  Leur moyenne donne la note finale, et la page des résultats montre les deux
  pour chaque jeu. Le Bureau vote désormais comme tout le monde.
- **Jury spécial** : sur la page d'une jam, le Bureau crée un lien d'invitation
  par personne, sans compte ni Discord. Elle confirme sa place, puis note les
  jeux sur sa page `/jury/…` (migration 0038).
- **« Meilleur jeu » se calcule** à partir des autres catégories, selon leur
  poids (Winter Jam : gameplay 35, originalité 25, direction artistique 20,
  finition 20).
- **« Coup de cœur du public »** : une catégorie que seuls les votes décident.
- **« Comment noter »** : ce que veut dire chaque note, et quoi regarder dans
  chaque catégorie, avec son poids.

## Décembre 2026 — rendre un gros jeu, voter, être champion

- **Envoi par morceaux** : le fichier d'un jeu part par morceaux de 4 Mo, avec
  une barre de progression. L'hébergeur coupe toute requête au bout de cinq
  minutes ; désormais un morceau raté repart, et un envoi interrompu reprend
  où il s'était arrêté.
- **Trois jeux notés au moins** : à la publication, les votes de quelqu'un qui
  a noté moins de trois jeux ne comptent pas (moins s'il y en a moins à noter).
  La page de vote dit où chacun en est.
- **Badge « Champion de la Jam »** pour le meilleur jeu, en plus de « Vainqueur
  de Jam » (migration 0037).

## Décembre 2026 — la page d'une jam est plus claire

- **Support de présentation** : le Bureau dépose un PowerPoint, un ODP ou un
  PDF sur la page de la jam, le remplace ou le retire. Les membres le
  téléchargent dès que la jam commence ; avant, seul le Bureau le voit, pour
  ne pas dévoiler le thème (migration 0036).
- **Inscrire un membre** : le Bureau inscrit quelqu'un qui le demande, même
  s'il n'a jamais ouvert la plateforme. Il reçoit sa propre équipe, à son
  pseudo par défaut ; l'inscription est notée dans le journal.
- La présentation a sa section « À propos », avec ses retours à la ligne.
- Une équipe sans jeu est « Inscrit » avant le début, « En création »
  pendant la jam, puis « Pas de jeu rendu ».
- La liste des jams affiche la fin des rendus et celle du vote.

## Décembre 2026 — la plateforme est à l'heure du Bénin

- Les heures saisies (séances, jams) étaient enregistrées comme de l'UTC :
  une jam à 20 h s'ouvrait à 21 h, et une séance n'était « commencée »
  qu'une heure trop tard. Elles sont maintenant lues et affichées à l'heure
  du Bénin (UTC+1), sur la plateforme, dans les annonces et par le bot
  (`gamecloud_shared::clock`).
- Migration 0035 : les séances et les jams déjà enregistrées reculent d'une
  heure en base, et gardent donc l'heure affichée.

## Novembre 2026 — l'XP de Kumo et celle de la plateforme restent synchronisées

- **Dans les deux sens, au taux de 5 XP Kumo pour 1 XP plateforme**
  (`KUMO_XP_PER_PLATFORM_XP`). La plateforme garde la priorité : elle ne
  reprend jamais d'XP à Kumo, et ce que Kumo a gagné n'est pas abandonné.
- **Kumo → plateforme** : Kumo déclare l'XP gagnée en parlant (compteur
  cumulatif, hors `/add-xp`, `/set-xp` et XP venue de la plateforme). La
  plateforme crédite `floor(total / 5)` moins ce qu'elle a déjà payé,
  sans multiplicateur, tracé « Synchro Kumo » dans le journal. Un membre pas
  encore inscrit est payé à sa première connexion.
- **Plateforme → Kumo** : toute l'XP donnée par la plateforme (GitHub,
  présences, quêtes, ajustements du Bureau, positifs ou négatifs) est
  recopiée sur Kumo, ×5. Le report 1:1 de septembre et l'XP déjà payée
  par Kumo en sont exclus, pour ne jamais revenir à Kumo.
- **Point de départ** : les 10 membres du relevé du 14/09 repartent de leur
  XP reportée (seul ce qu'ils ont gagné depuis est payé) ; les autres, de
  l'XP Kumo qu'ils avaient le jour du branchement (le reset est respecté).
- L'XP de chat n'entre pas dans le score d'implication.
- Migration 0033. Endpoints `POST /api/sync/kumo/activity` et
  `GET /api/sync/kumo/platform-xp`, protégés par `KUMO_SYNC_API_KEY`
  (fermés si elle est absente). Kumo appelle la plateforme toutes les
  5 minutes (`PLATFORM_SYNC_URL`, `PLATFORM_SYNC_KEY` dans son `.env`).

## Novembre 2026 — game jams internes

- **Le Bureau organise une jam** depuis la page Game jams : titre, thème
  (caché jusqu'au début), règles, trois dates (début, fin des rendus, fin
  du vote), taille maximale des équipes, XP de participation et
  **catégories de récompense** (nom, récompense, XP), avec cinq catégories
  proposées par défaut. L'ouverture est annoncée sur Discord.
- **Les membres** forment une équipe (seul ou à plusieurs, une équipe par
  personne et par jam), ajoutent leurs coéquipiers par pseudo, puis rendent
  leur jeu pendant la jam : un lien (itch.io…) et/ou un fichier de 500 Mo
  maximum, remplaçable jusqu'à la fin des rendus.
- **Le vote** : chaque membre note chaque jeu de 1 à 5 dans chaque
  catégorie, sauf le sien ; le Bureau vote comme jury. Chaque catégorie est
  décidée moitié jury, moitié membres (un groupe qui n'a pas voté n'est
  pas compté comme zéro). Égalité : plus de votes, puis premier rendu.
- **Les résultats**, publiés une fois par le Bureau, désignent les gagnants
  et paient, dans la même transaction, l'XP de participation et le badge
  Jammeur à tous ceux qui ont rendu un jeu, l'XP de la catégorie et le
  badge Vainqueur de Jam aux gagnants, puis les annoncent sur Discord.
- Rendre un jeu compte dans l'**implication** comme un projet publié.
- Les messages d'erreur ne montrent plus « error running server function:
  validation error: » : seul le message, en français, s'affiche.
- Migration 0031. Logique des phases et du classement dans
  `gamecloud_shared::jams`, testée.

## Novembre 2026 — implication, crédits et fiche pour l'école

- **Niveau d'implication de 1 à 5**, calculé par la plateforme à partir de
  ce qu'elle enregistre déjà, mois par mois sur l'année scolaire
  (septembre-août), le mois en cours sur ses 30 derniers jours. Score sur
  100 : production 35 (GitHub, projets lancés et publiés, partages,
  ressources acceptées), présence 30 (séances scannées sur séances
  tenues), régularité 25 (jours actifs), entraide 10 (relectures, quêtes).
  Seuils 15 / 35 / 60 / 80. Sans séance dans le mois, la présence ne
  pénalise personne. L'XP donnée à la main et l'XP reportée de Kumo ne
  comptent pas. Calcul dans `gamecloud_shared::involvement`, testé.
- **Il faut le mériter** : pas de période de grâce. On monte dès que c'est
  mérité, on descend d'un niveau par mois au plus. **Planchers** : Bureau
  et responsable de track au niveau 3, co-responsable au niveau 2. Le
  **président et le vice-président** peuvent forcer le niveau de l'année
  (motif obligatoire, tracé au journal) et écrire les remarques de la fiche.
- **Crédits recommandés** : 0, 0, 1, 2, 3 selon le niveau de l'année
  (moyenne des mois). 3 crédits exigent le niveau 5. L'école décide.
- **Ma fiche** (`/fiche`, nouveau lien du menu « Moi ») : chacun y renseigne
  prénom, nom et promotion (Tek1 à Tek5, MSc, Autre), voit son niveau, le
  détail des axes et ce qui lui manque, et exporte sa fiche en PDF
  (`/fiche/imprimer`, document noir sur blanc). Onglet « Implication » sur
  le profil. Le Bureau a un onglet « Implication » avec tous les membres et
  « Toutes les fiches (PDF) ». Migration 0029.
- **Implication maximale garantie** (migration 0030) : le président et le
  vice-président par leur office, et yange4legend, dragon710538 et
  y4n1s_79131 nommément, affichent toujours « 5 / 5, implication
  maximale » et 3 crédits recommandés. Leur analyse (score, axes, mois)
  reste calculée normalement. Le président ou le vice-président l'accorde
  ou la retire depuis l'onglet Implication du Bureau (tracé au journal).
- La fiche PDF ne contient plus le tableau mois par mois.
- **Correctif** : sur certaines pages (dont le Bureau et le profil), la
  citation était choisie différemment par le serveur (64 bits) et le
  navigateur (32 bits), ce qui cassait l'hydratation de la page. Calcul
  désormais en entiers de taille fixe.

## Novembre 2026 — citations, salon du Bureau

- **Citations inspirantes** partout : une citation du jour en pied de page
  de chaque écran (différente selon la page), et en grand sur le tableau
  de bord, l'accueil visiteur, le profil, les tests d'entrée, la page de
  candidature et le Bureau, avec « Une autre » pour en tirer une nouvelle.
  Une quarantaine de citations (game design, code, création, proverbes
  africains, devises maison), chacune attribuée à ce que l'auteur a
  réellement dit ou écrit — les attributions douteuses sont écartées.
  Primitive `Quote`, montrée sur `/design`.
- **Page 404** : « Zone non cartographiée », retour au point de sauvegarde.
- Barres de défilement aux couleurs néon.
- **Salon du Bureau** : `DISCORD_BUREAU_CHANNEL_ID` pointait vers
  `🏛gc-bureau`, supprimé ; il pointe désormais vers `🏛bureau`
  (`1443521467252740204`). Réunions du Bureau et demandes des candidats y
  arrivent de nouveau.

## Novembre 2026 — refonte de l'interface

Tous les écrans, d'un coup, par les tokens et les primitives :

- **Panneaux en verre** : chaque section, liste, état vide, conversation ou
  formulaire de premier niveau repose sur un panneau à coins HUD. Plus
  rien ne flotte sur l'image de fond, dont le voile s'épaissit sous le
  contenu. Les pages « détail » prennent toute la largeur.
- **Hiérarchie** : boutons en casse normale, action principale remplie du
  dégradé néon, boutons fantômes vraiment discrets ; étiquettes en pastilles
  lisibles ; chiffres clés en tuiles.
- **Tableau de bord** : un bandeau (avatar, titres, XP, série, chiffres),
  puis quêtes et prochaine séance côte à côte, à hauteur égale.
- **Profil en onglets** (Titres, Tracks, Badges, Mes droits, Activité), tout
  s'imprime quand même ; badges en grille, verrouillés tant qu'ils ne sont
  pas obtenus ; les sept « Observateur » deviennent « Observateur · 7 tracks ».
- **Bureau en onglets** (Offices et nominations, XP et quêtes, Journal) ;
  le journal parle français (« XP attribuée à la main », montant, motif…).
- **Candidature** : un parcours en quatre étapes montre où en est le
  candidat, l'étape en cours brille.
- **Accueil visiteur** : une seule action principale, « Rejoindre
  l'association » ; se connecter et écrire à Kumo viennent ensuite.
- **Effets** : apparition des blocs en cascade, reflet sur la barre d'XP,
  liseré néon qui coule sous la barre du haut, balayage de lumière sur les
  cartes, étapes numérotées en filigrane. Tous coupés si le système demande
  moins d'animations.
- Plus aucun emoji dans l'interface (Mes droits, menu des offices) ;
  Discord garde les siens.
- Nouvelles primitives montrées sur `/design` : `TabPanel`, `Journey`,
  carte `locked`. Onglets défilants sur téléphone.

## Novembre 2026 — tests d'entrée sans compte Discord

Passer un test d'entrée exigeait de se connecter avec Discord. C'est
remplacé par une **préinscription sur le site**, sans aucun compte
(migration 0028, table `entrance_applications`) :

1. Sur `/tests`, le candidat choisit un test ouvert et remplit
   `/tests/:id/preinscription` : nom, e-mail, GitHub, nom d'utilisateur
   Discord (l'identifiant unique, vérifié), motivation.
2. Il arrive sur **sa page de suivi** `/candidature/:token`. Le lien est
   sa seule clé : la plateforme n'envoie pas de mail, seul le hash du
   jeton est stocké, et le Bureau peut lui renvoyer un nouveau lien
   (l'ancien cesse de marcher).
3. **Première demande** : le Bureau autorise ou refuse l'accès au sujet.
   Le sujet n'est plus téléchargeable sans cette autorisation.
4. Le candidat télécharge le sujet et **rend son travail** depuis sa page,
   remplaçable jusqu'à la clôture.
5. **Deuxième demande** : le Bureau admet ou refuse. L'admission crée
   l'invitation au serveur, et « Rejoindre le serveur Discord » sur la
   page du candidat l'y redirige.

Chaque demande prévient le Bureau dans **son salon privé uniquement**
(jamais le salon public : le message nomme quelqu'un qui n'est pas
membre). Le formulaire public est limité comme la connexion
(`RATE_LIMIT_SENSITIVE_PER_MIN`). Les rendus faits par l'ancien parcours
Discord restent lisibles et jugeables par le Bureau (« Anciens rendus »).

## Septembre 2026 — plus de mail du tout

La vérification d'adresse Epitech est supprimée, pas seulement désactivée
(migration 0027) : pages `/onboarding/email` et `/onboarding/verify`
(qui redirigent désormais vers le profil), routes `POST /api/auth/email`
et `/api/auth/verify`, service de code à usage unique, envoi de mail,
validateur `@epitech.eu`, table `email_otps`, colonnes `users.email` et
`users.email_verified`, variables `SMTP_*` (qui étaient *obligatoires* au
démarrage), dépendances `lettre` et `argon2`. Les deux messages du bot qui
disaient encore « vérifie ton adresse Epitech » ont été réécrits.

Se connecter avec Discord est désormais la totalité de l'inscription.

## Septembre 2026 — nommer depuis la plateforme, *Mes droits*

- **Offices du Bureau** : le panneau Bureau permet enfin d'attribuer et
  de retirer un office. Il n'existait qu'une route API.
- **Tout le serveur est nommable** : les deux formulaires de nomination
  proposent les 32 membres du serveur Discord, pas seulement les 7 qui
  s'étaient déjà connectés. Un compte est créé à la volée ; à la
  première connexion la personne retrouve son office ou son titre.
- **Mes droits** : chaque profil liste ce que le membre peut faire et ce
  qui le lui donne, calculé à partir de `Authority::can` — la liste ne
  peut pas promettre une action refusée ensuite.
- Une nomination prévient la personne en privé et met son rôle Discord à
  jour, sans autre manipulation.
- **Offices cumulables** (migration 0026) : une personne peut tenir
  plusieurs offices — Inari est secrétaire *et* trésorière. `offices` est
  la liste écrite, triée dans l'ordre protocolaire ; `bureau_role` devient
  une colonne calculée (le premier office) pour ce qui n'affiche qu'un
  titre. Les permissions tiennent compte de tous les offices, Discord pose
  tous les rôles, et *Mes droits* nomme pour chaque droit l'office qui le
  donne. Le panneau propose « Ajouter cet office » et « Retirer cet
  office » ; ni l'un ni l'autre ne remplace les offices déjà tenus.

## Septembre 2026 — suppression de la barrière mail, nominations réparées

### Le mail Epitech ne barre plus le rang

Un membre restait `Pending` tant qu'il n'avait pas vérifié une adresse
`@epitech.eu`, et à ce rang la matrice de permissions refusait tout.
Conséquence en production : **fred040 avait 14 844 XP et s'affichait
`⏳ L'Aspirant`**, sans pouvoir créer un projet ni utiliser son poste de
vice-président. Six membres sur sept étaient gelés ainsi.

Deux contraintes `CHECK` imposaient la même règle en base, si bien que
corriger le code seul n'aurait rien changé — Postgres aurait refusé la
mise à jour. La migration 0025 les retire et recalcule tous les rangs à
partir de l'XP déjà acquise.

Être sur le serveur Discord est désormais le seul test d'appartenance.

### Les nominations qui ne nommaient personne

`set_role` était un `UPDATE ... WHERE user_id = ... AND track = ...`.
Nommer quelqu'un responsable d'une track qu'il n'avait **pas rejointe**
ne touchait aucune ligne, la fonction renvoyait `Ok`, et l'interface
affichait « Nomination enregistrée » alors que rien ne s'était produit.

Le journal d'audit en portait la trace : trois nominations enregistrées
le 15 septembre, dont une — *yange4legend, responsable Visual Art* —
n'existait nulle part ailleurs. Elle a été rejouée.

La requête est devenue un `INSERT ... ON CONFLICT` : nommer quelqu'un
l'inscrit à la track, et réadmet celui qui l'avait quittée. Une
nomination identique ne touche toujours aucune ligne, donc ne notifie
personne inutilement.

`set_bureau_role` souffrait du même silence et renvoie maintenant
`NotFound` quand l'identifiant ne correspond à personne.

### « Membre » ne veut plus dire « mail vérifié »

La barrière ne se limitait pas au rang : le mail vérifié servait aussi de
**définition du membre** dans toute la plateforme. Un compte sans mail
vérifié ne voyait pas Projets, Partages, Classement ni Ressources dans
la navigation, se voyait refuser le tableau des tracks, ne pouvait pas
**scanner un QR de présence**, ni rejoindre une track, ni proposer une
ressource, ni partager un fichier. Côté Discord, `/leaderboard` et le
salon `gc-classement` ne listaient que les mails vérifiés — fred040,
premier en XP, en était absent.

Il n'existe plus qu'une définition, `users::is_member` : **ne pas être
candidat** — c'est-à-dire être sur le serveur Discord (vérifié par le
bot à la connexion), occuper un office, ou avoir été admis par le
Bureau. Toutes les gardes web, les fonctions serveur, les routes REST et
le bot passent par elle. Les boutons « Vérifier mon adresse » ont été
retirés ou remplacés par le test d'entrée pour les candidats.

### La production redémarre toute seule

Rien ne relançait GameCloud après un redémarrage de la machine : la
plateforme est tombée au reboot du 21 septembre et personne ne l'a vu.
Web et bot tournent désormais en services systemd utilisateur
(`~/.config/systemd/user/gamecloud-{web,bot}.service`), avec
`Restart=on-failure` et le *lingering* activé, donc ils démarrent au
boot sans session ouverte et reviennent seuls après un plantage.

```
systemctl --user status gamecloud-web gamecloud-bot
journalctl --user -u gamecloud-bot -f
systemctl --user restart gamecloud-web     # après un nouveau build
```

---

## Septembre 2026 (suite) — tests d'entrée, admission, contacter Kumo

### Tests d'entrée

Une page **🎓 Tests d'entrée**, visible seulement par le Bureau et par les
comptes qui ne sont pas encore membres vérifiés. Un membre ordinaire ne la
voit pas, ni dans le menu ni par l'adresse.

- **Le Bureau** ouvre un test : titre, consignes, durée en heures et sujet
  en PDF (un faux PDF est refusé). Il télécharge les rendus, **admet** ou
  **refuse** chaque candidat, peut clore un test plus tôt ou le supprimer
  avec son sujet et ses rendus.
- **Les candidats** téléchargent le sujet et rendent un fichier, avec un
  mot pour le Bureau, remplaçable jusqu'à la fin du test. Ils voient
  ensuite le résultat.

Aucun GitHub : les fichiers restent sur le serveur, dans `TESTS_DIR`
(par défaut `data/tests`).

Une personne extérieure les trouve sans compte : lien « 🎓 Tests
d'entrée » dans le menu, bouton sur l'accueil, et une page qui explique
comment rejoindre l'association et liste les tests ouverts (titre,
consignes, date de fin). Le sujet et le rendu demandent de se connecter.

### Admission

S'inscrire demande désormais d'être admis, sauf pour qui est déjà sur le
serveur Discord :

- à la connexion, un compte non vérifié qui est déjà sur le serveur
  s'inscrit comme avant ;
- sinon, c'est un **candidat** : il arrive sur les tests d'entrée, et la
  vérification de l'adresse Epitech lui est refusée ;
- quand le Bureau l'admet, une **invitation au serveur** à usage unique,
  valable 7 jours, est créée automatiquement et s'affiche sur sa page
  Tests. L'inscription s'ouvre ensuite.

Si Discord ne répond pas à la connexion, le statut déjà connu est gardé.
La plateforme lit `DISCORD_TOKEN`, `DISCORD_GUILD_ID` et
`DISCORD_INVITE_CHANNEL_ID`.

### Contacter Kumo

Un onglet **💬 Contacter Kumo**, ouvert à tous, avec un chat qui ne
demande pas de compte. Quelqu'un qui ne partage aucun serveur avec le bot
ne peut pas lui écrire en privé sur Discord : c'est pour lui que le chat
existe.

En arrière-plan, le bot poste chaque message dans le salon privé
`🤖relais-kumo`, où Kumo lit, et range la réponse dans la conversation.
Les messages privés au bot sur Discord passent par le même relais.

**Le Bureau peut répondre à la place de Kumo** : dans `🤖relais-kumo`,
« Répondre » sur le message relayé envoie la réponse à la personne,
signée de son nom ; ✅ confirme la livraison. Seuls les postes attribués
sur la plateforme comptent, et un message qui ne répond à rien reste dans
le salon.

Contre le spam : 1 000 caractères par message, 8 messages par 10 minutes
par conversation, 100 messages en attente au plus.

### Accès

- **Connexion** : le bouton « Connexion Discord » est remplacé par le logo
  Discord, et tous les liens « se connecter avec Discord » des pages
  (profil, classement, onboarding, partages, invitations à se connecter)
  aussi. Le libellé reste pour les lecteurs d'écran et en infobulle.
- **Ressources** : proposer une ressource demande un compte vérifié.
- **Calendrier** : réservé aux personnes connectées, comme le bandeau
  « À venir » de l'accueil.

**Corrigé** : le test `track_list` attendait encore l'ancien libellé
« Observateur » sans emoji.

## Septembre 2026 (suite) — partages, salons d'annonces, classement réservé

### Partages

Une page **Partages** (📦 dans le menu) où tout membre inscrit dépose un
**fichier** (zip, script, pdf, build… jusqu'à 500 Mo) ou un **lien**
(itch.io, GitHub, Drive…) : un script, du lore, un jeu, des assets. Tous
les membres peuvent télécharger, et chaque partage affiche son **nombre de
téléchargements** — les liens aussi, parce qu'ils passent par la
plateforme. Filtre par type, retrait par l'auteur ou la modération.

Pas d'XP pour un partage : ça récompenserait la quantité, pas la qualité.

Les fichiers sont gardés dans `SHARES_DIR` (par défaut `data/shares`), avec
leur SHA-256. En production, ce dossier doit être sur un volume qui
survit aux redéploiements.

**Corrigé** : télécharger un build dont le nom contient un accent ou un
guillemet cassait la réponse.

### Salons d'annonces

- **`📦partages`** annonce chaque nouveau partage, avec un lien vers la
  page.
- **`📚ressources`** annonce chaque ressource **validée**, avec son lien.
  Les demandes de validation restent dans `🔍a-valider` ou le salon de la
  track : une ressource non validée n'est pas montrée aux membres.

Les deux salons existaient déjà — `🪄créations` et `📰veille-gamedev` —
et ont été renommés plutôt que doublés. Aucun des deux ne retombe sur
`📢annonces` s'il n'est pas configuré.

### Classement réservé aux inscrits

Le classement nomme les membres et leur XP : il n'est plus visible par
quelqu'un qui n'a pas de compte vérifié. Sur la plateforme, la page le
dit, et le lien du menu, le bouton de l'accueil et l'API disparaissent ou
refusent. Sur Discord, `#🏅classement` n'est lisible que par les rôles de
titre membre — le bot remet la permission si on la change à la main — et
`/leaderboard` comme la mention « le classement » répondent de s'inscrire.

## Septembre 2026 (suite) — réunions du Bureau, rail de navigation, bot qui répond

### Réunions du Bureau

Un événement a désormais une **portée** : toute l'association, une track,
ou le Bureau seul. Une réunion de bureau n'apparaît sur le calendrier de
personne d'autre — le filtrage se fait en SQL, parce qu'une ligne qui
arrive dans le navigateur et n'est simplement pas dessinée n'est pas
privée.

L'annonce part dans `🏛bureau`, le salon du Bureau qui existait déjà, en
taguant le rôle Bureau. Un second salon `🏛gc-bureau` avait d'abord été
créé parce que le bot n'avait pas accès au premier ; il a les droits
administrateur désormais, et deux salons Bureau n'avaient pas lieu
d'être. Le journal d'audit y retombe aussi quand aucun salon dédié n'est
configuré, ce qui retire `🏛gc-journal`, resté vide.

### Une interface de jeu

- **Accueil** : un visiteur voit le pitch, les trois gestes du jeu
  (choisir ses tracks, gagner de l'XP, monter en titre), l'échelle des
  titres et les tracks. Un membre connecté voit à la place son panneau de
  mission : ses titres, l'XP avant le prochain, sa série, sa place.
- **Échelle des titres** partout où l'on progresse, avec le titre atteint
  marqué « VOUS » et le dernier titre caché tant que personne ne l'a.
- **Classement** : podium des trois premiers, titre et couleur de chacun.
  Les comptes créés d'avance y figurent avec le titre que vaut leur XP.
- **Profil** : avatar remplacé par l'initiale quand il manque, progression
  vers le prochain titre de chaque track, badges verrouillés ou brillants.
- **Barre du haut** : une jauge vers le prochain titre sous le nom.
- **Quêtes** : récompense mise en avant, tampon « ACCOMPLIE ».
- Polices du design enfin chargées, fond en grille, panneaux et lueurs aux
  couleurs du rang ou de la track, animations désactivées pour qui a
  demandé moins de mouvement.

**Corrigé** : sur téléphone, les pages débordaient en largeur (bouton de
connexion et titre coupés) ; le classement « Saison » était vide parce que
l'XP reportée n'était rattachée à aucune saison ; sur le profil, les
tracks s'écrasaient en colonne étroite.

### Des titres, pas des niveaux

La plateforme n'affiche plus de « Niveau 7 ». Le profil montre la
progression vers le **prochain titre** (« Prochain titre : ⚡ Compagnon de
Guilde — 230 / 400 XP »), la barre du haut le titre actuel, et le
classement n'a plus de colonne niveau. Dans chaque track, on porte un
titre : 👁️ Observateur, 🔨 Contributeur, 🔍 Relecteur, 🧭 Mentor,
⚔️ Co-responsable, 👑 Responsable. `/profil`, `/track` et la réponse
quand on tague le bot montrent les mêmes titres.

### L'XP d'avant l'inscription n'est plus perdue

Toute l'XP passe par `xp::grant` sur la plateforme — GitHub, DraftBot,
présences, quêtes, ajustements du Bureau — et c'est lui qui recalcule
titre, badges et annonces. Mais une montée de niveau DraftBot d'un membre
qui ne s'était pas encore inscrit était **ignorée**. Elle est maintenant
gardée (`draftbot_pending_levels`) et payée à sa première connexion.

### La plateforme décide, Discord suit

Les tracks se choisissent sur la plateforme, les postes du Bureau s'y
attribuent, les titres suivent l'XP. Le bot ne lit plus les rôles Discord
pour les appliquer à la plateforme : il recopie la plateforme sur Discord
(poste, accès `👑✨️Bureau✨️`, titre global, tracks), tout de suite après
chaque changement (`RoleSync` dans l'outbox) et à chaque passe périodique.
Un rôle modifié à la main sur Discord est remis en place.

Les rôles Discord sont rangés du plus important au moins important —
postes du Bureau, titres de membre, tracks — et partout où l'on voit un
membre (profil, barre du haut, `/profil`, `/track`, classement), ses
titres apparaissent dans ce même ordre.

### Report de l'XP Kumo

`scripts/reset-progression.sql` remet la progression à zéro, sauf les
postes du Président et du Vice-président, et reporte l'XP Kumo de chacun
dans son XP globale — le titre de membre, jamais un titre de track.
Un membre qui n'est pas encore inscrit la reçoit à sa première connexion
(`legacy_xp`). Les membres du Bureau ont leur compte créé d'avance (Fred
Vice-président, Kim Secrétaire, et Erwan, Yan, Yann-Ange, crimad sans
poste pour l'instant) ; sur Discord, un compte qui n'a pas encore validé
son email montre déjà le titre que vaut son XP — la validation ouvre les
droits sur la plateforme, pas la reconnaissance. En terminant son inscription, un membre prend directement
le titre que son XP lui vaut, au lieu de repartir d'Initié.

### Poste provisoire du Bureau

`🏛 Membre du Bureau` (`Provisional`) garde l'accès aux salons du Bureau à
un membre dont le poste n'est pas encore décidé, sans rien ouvrir sur la
plateforme : ni panneau d'administration, ni réunions du Bureau. Erwan,
Yan, Yann-Ange et crimad le portent en attendant leur poste.

### Présences

`✅presences` (📌 Informations) reçoit une ligne à chaque présence scannée
par QR, avec l'XP gagnée. Sans repli vers les annonces : une ligne par
scan y noierait tout le reste.

### DraftBot suspendu

La plateforme est le seul système d'XP *propre* (Kumo y est relié, voir plus haut). Le pont DraftBot → XP est coupé
(`DRAFTBOT_ENABLED=false`), le rôle DraftBot n'a plus aucune permission
et n'a plus accès à `🏆level`. Pour le réactiver : remettre les
permissions du rôle à `396579302911`, retirer l'exception sur `🏆level`,
et `DRAFTBOT_ENABLED=true`.

### Classement et guide tenus par le bot

`🏅classement` et `📖guide` existaient mais restaient vides. Le bot y
tient chacun un message unique, modifié sur place à chaque passe de
synchronisation plutôt que republié.

### Accès Bureau

Les salons du Bureau s'ouvrent au rôle `👑✨️Bureau✨️`, pas aux seize
postes. Un poste attribué sur Discord sans ce rôle donnait des droits sur
la plateforme mais pas l'accès à `🏛bureau` : le bot l'ajoute désormais.
Il ne le retire jamais.

### Plus de catégorie « GAMECLOUD OS »

Tous les salons sont pilotés par la plateforme ; ils ont rejoint les
catégories existantes et perdu le préfixe `gc-` (`🎯quetes`,
`🏅classement` et `📖guide` dans 📌 Informations ; `🏆hall-of-fame` et
`🔍a-valider` dans 🗃 Projet et développement).

### Salons en doublon

`scripts/migrate-legacy-channels.sh` supprime les salons qui en doublent
un autre, `📣gc-annonces`, `🏛gc-bureau` et `🏛gc-journal` compris. Il ne
supprime plus `🏆level` : c'est le salon où le bot lit les montées de
niveau de DraftBot (`DRAFTBOT_CHANNEL_ID`), et le retirer aurait coupé la
synchronisation de l'XP.

### Navigation

La barre horizontale est devenue un **rail vertical groupé** (Moi ·
Association · Responsabilités). Dix destinations sur une ligne finissaient
soit par passer à la ligne, soit par défiler horizontalement sur
téléphone. Le rail devient une barre d'icônes en dessous de 1080 px, puis
une barre basse sur téléphone, où le pouce l'atteint.

### Le bot répond quand on le tague

Il reconnaît quatre intentions — profil, classement, quêtes, agenda — en
tolérant les accents et les formulations approximatives, et répond
directement plutôt que de renvoyer vers un menu. Les réunions du Bureau
sont exclues de sa réponse « agenda » : il répond dans le salon où la
question est posée, qui peut être public.

### Corrigé

- `EventScope::parse` acceptait une track sur une réunion de bureau ;
  elle aurait pu être classée sous une discipline et apparaître dans
  l'agenda de cette track. C'est un test ajouté pour l'occasion qui a
  trouvé l'écart entre le modèle Rust et la contrainte SQL.

---

## Septembre 2026 (suite) — calendrier, présence, notation par track

Les fonctions serveur ne répondaient à aucune route : elles étaient
déclarées sous `/api`, où elles entraient en collision avec l'API REST,
et le gestionnaire `handle_server_fns` n'était jamais enregistré. Aucune
page ne pouvait donc charger quoi que ce soit dans le navigateur. Elles
vivent maintenant sous `/_fn`, qui leur est réservé.

### Ce qui a été ajouté

**Calendrier** (`/calendar`) — séances, ateliers, game jams, réunions,
échéances, présentations. Grille mensuelle qui se replie en agenda sur
téléphone. Les événements s'annulent, ne se suppriment pas : des
présences pointent dessus.

**Présence par QR** — celui qui a les droits génère le code depuis la
page de l'événement ; il est valable pour une durée qu'il choisit
(plafonnée à 24 h). Le code encode un **lien**, pas le jeton brut :
n'importe quel appareil photo l'ouvre, alors que presque aucun ne sait
passer une chaîne décodée à une page web — Firefox et Safari n'ont même
pas `BarcodeDetector`.

**Tableau par track** (`/tracks/{id}`) — ses membres classés par rôle,
les projets qu'elle juge, ses notes, sa moyenne, ses séances.

**Notation** — une note sur 100 accompagne le verdict de chaque track.
Elle est facultative : approuver est une barrière, noter est un
jugement, et un relecteur qui ne veut qu'ouvrir la barrière n'a pas à
inventer un chiffre.

### Ce qui a été corrigé

**Le nom affiché était l'identifiant Discord.** La base ne stockait que
le matricule ; chaque liste, chaque ligne de journal affichait dix-huit
chiffres. Le pseudo et le nom d'affichage sont désormais enregistrés à
la connexion **et** par le bot pour les membres qui ne se sont jamais
connectés.

**Un membre ne revoyait jamais son propre projet.** La liste passait
`false` en dur pour « inclure le non publié », donc elle ne montrait que
les projets publiés — même à l'auteur et au responsable de la track. La
visibilité est maintenant calculée : publié = public, en cours = visible
aux tracks concernées et à l'auteur.

**Créer un projet depuis l'interface ne créait pas de dépôt GitHub.** La
documentation de la fonction le promettait, mais seule la route REST
provisionnait. La logique est partagée ; les deux chemins créent le
dépôt.

**Un membre pouvait être payé deux fois pour une séance** si
l'organisateur réimprimait le code : chaque impression est un jeton
distinct. Un index unique sur `(user_id, event_id)` le rend impossible.

**`events::create` ne liait jamais son `created_by`.** L'insertion aurait
échoué à la première utilisation.

---

## Septembre 2026 — audit, corrections, et fin de la plateforme

Cette version part d'un audit complet du code et corrige ce qu'il a
trouvé, puis termine les fonctionnalités qui n'existaient qu'en base de
données.

**Résumé :** 27 → **149 tests**, 13 → **46 routes**, 8 → **20 tables
réellement utilisées**, 2 pages placeholder → **9 pages réelles**.

---

## 🔐 Sécurité

### Secrets factices acceptés au démarrage

`JWT_SECRET`, `DRAFTBOT_API_KEY` et `GITHUB_WEBHOOK_SECRET` étaient
encore les valeurs `change-me…` de `.env.example`. La seule vérification
était une longueur ≥ 32 octets, qu'un placeholder passe sans problème.
Un `JWT_SECRET` devinable permet de forger un token d'accès pour
n'importe quel UUID — c'est-à-dire n'importe quel compte.

**Correction** : `Config::from_env` refuse désormais de démarrer si un
secret est trop court **ou** commence par l'un des préfixes documentés
(`change`, `your-`, `replace`, …).

> ⚠️ **Le `.env` réel était inclus dans `gamecloud-os.zip`**, avec un
> token de bot Discord et un client secret d'apparence valide. S'il a été
> partagé, il faut les régénérer dans le portail Discord Developer.

### Force brute sur l'OTP

`verify_otp` bloquait après 5 tentatives, mais `upsert_otp` supprimait la
ligne et la réinsérait avec `attempts = 0`. Il suffisait de redemander un
code pour récupérer 5 essais — indéfiniment, sur un secret à 6 chiffres.

**Correction** : un compteur `cumulative_attempts` qui survit aux
renvois, un délai minimum entre deux demandes (60 s), et un plafond de
renvois (5). L'adresse est aussi vérifiée comme libre **avant** l'envoi
du code, pour que l'endpoint ne serve pas à spammer une boîte mail.

### Aucune limite de débit

`ARCHITECTURE.md` annonçait une couche Tower de rate limiting depuis le
début ; `middleware/` ne contenait que `auth` et `github_signature`.

**Correction** : `middleware/rate_limit.rs`, une fenêtre fixe par IP,
plus stricte sur les endpoints sensibles (OTP, login, scan, sync).

### Autres

- **Changement d'email après vérification** — `Action::SubmitEpitechEmail`
  exige `rank == Pending`, mais le handler ne consultait jamais la
  permission. Un membre vérifié pouvait revérifier une autre adresse.
- **CORS permissif** sur une API authentifiée par cookie → restreint à
  `PUBLIC_ORIGIN`.
- **Tokens QR en clair en base** → hachés en SHA-256, comme les refresh
  tokens l'étaient déjà.
- **`/api/sync/draftbot`** parsait le corps JSON *avant* de vérifier la
  clé d'API, et faisait confiance à `new_level` (jusqu'à 9999 → 49 995
  XP). Le corps n'est plus lu avant authentification, le niveau est
  plafonné, et un même niveau n'est payé qu'une fois.

---

## 🐛 Correction de logique

### Le QR de présence n'était valable que pour une personne

`claim_qr_token` posait `is_used = TRUE` au premier scan. À une session
du lundi, le premier membre à scanner prenait l'XP et les autres
recevaient `410`. La fonctionnalité ne pouvait pas faire ce pour quoi
elle existe.

**Correction** : le token reste valable jusqu'à son expiration (ou une
capacité optionnelle), et un index unique sur `(user_id, qr_token_id)`
empêche un même membre de le réclamer deux fois.

### Le plafond quotidien ne plafonnait pas

`handle_push` coupait la valeur brute à 50, **puis** appliquait les
multiplicateurs (jusqu'à ×2,6) — soit 130 XP pour un plafond de 50. Le
compteur additionnait par ailleurs tout l'XP `GitHub` du jour, donc une
PR mergée mangeait le budget commits pendant que l'XP de PR n'était,
elle, jamais plafonnée.

**Correction** : `apply_daily_cap` s'applique **après** les
multiplicateurs, et le plafond commits ne compte que les lignes commits.

### Deux chemins d'attribution d'XP divergents

Le webhook appelait `grant_xp` ; le scan QR réécrivait sa propre
insertion et ne recalculait jamais le rang. L'XP de présence ne
promouvait donc personne.

**Correction** : un seul moteur, `db::queries::xp::grant`, qui porte
toute la cascade (multiplicateurs → plafond → ledger → totaux → rang →
niveau → série → track → quêtes → badges → annonces), en une
transaction.

### Le rang sautait `Initiate`

Le `CASE` SQL faisait passer un `Visitor` directement à `Apprentice` à
150 XP. Le moteur délègue maintenant à `GlobalRank::from_xp`, l'unique
source de vérité annoncée par la doc du crate partagé.

---

## ⚡ Mécaniques branchées mais mortes

Trois systèmes étaient entièrement câblés et n'avaient jamais fonctionné.

| Mécanique | Pourquoi elle ne marchait pas | Correction |
|---|---|---|
| **Séries (streaks)** | `streak_days` n'était jamais écrit, donc le multiplicateur valait toujours 1.0 | Calcul et écriture à chaque gain d'XP, avec `longest_streak` |
| **Tracks** | Rien n'insérait dans `track_memberships` : pas d'XP de track, pas de rôles de track, bonus multi-track figé à 1.0 | Étape 3 de l'onboarding + `/api/users/me/tracks` |
| **Annonces Discord** | Le bot interrogeait `notifications_outbox` — que personne ne remplissait | `services/notifications.rs`, écrit dans la transaction de l'événement |

---

## 🆕 Nouveau

- **Saisons** — le classement vit est borné à la saison ouverte. Les
  rangs, niveaux et badges restent cumulatifs.
- **Moteur de quêtes** — progression automatique depuis les événements
  d'XP, complétion idempotente, paiement sans multiplicateur.
- **Moteur de badges** — 11 badges automatiques réévalués après chaque
  gain ; 4 badges restent à la main du Bureau.
- **Pipeline projets** — cycle de vie complet, validation par track avec
  retour écrit obligatoire sur un refus, rareté dérivée du nombre de
  tracks satisfaites, Hall of Fame et paiement de toute l'équipe.
- **Bibliothèque de ressources** — soumission, validation, un vote par
  membre.
- **Journal d'audit** — `audit_logs` a enfin un auteur d'écriture.
- **API membres et admin** — profil, historique, tracks, badges, quêtes,
  classements, feuille de personnage, panneau Bureau.
- **Rôles Discord** — les rangs sont reflétés sur de vrais rôles du
  serveur (opt-in via `DISCORD_GUILD_ID`).

### Frontend

`/projects` et `/leaderboard` n'étaient plus des placeholders : vraies
pages, plus `/quests`, `/scan`, `/projects/:id`, `/onboarding/tracks`, et
un profil transformé en feuille de personnage (niveau, série, tracks,
badges, ledger).

---

## 🧹 Qualité

- Suppression des quatre « ancres d'import » (`let _ = (…)`,
  `_STATUS_ANCHOR`, `keep import alive`).
- `mailer.rs` : nettoyage du patch manuel (`// ← this line was missing`).
- `GlobalRank` / `BureauRole` / `SpecialBadge` ont désormais `parse` et
  `as_str` dans le crate partagé ; les quatre copies locales de ces
  `match` ont disparu.
- `Option<CurrentUser>` fonctionne — l'extracteur que la doc du module
  promettait depuis le début n'existait pas.
- `SELECT *` remplacé par des listes de colonnes explicites.
- **Le dépôt est enfin sous git.**

---

## 📈 Évolution

| Métrique | Avant | Après |
|---|---:|---:|
| Tests | 27 | **149** |
| Routes HTTP | 13 | **46** |
| Tables utilisées / migrées | 8 / 20 | **20 / 23** |
| Pages réelles | 4 (+2 placeholders) | **9** |
| Commandes Discord | 4 | **6** |
| Multiplicateurs fonctionnels | 0 / 2 | **2 / 2** |
| `clippy::pedantic -D warnings` | passe | **passe** |

---

# Diagnostic et corrections — Mai 2026

Ce qui suit est le journal de la campagne précédente, conservé pour
mémoire.

## 🐛 Bugs critiques (bloquants)

### Bug #1 — Ton email Epitech était rejeté

**Symptôme** : impossible de soumettre `joachim.goeh-akue@epitech.eu`
à `/onboarding/email`. La regex côté serveur ET la contrainte CHECK
en base de données rejetaient les **hyphens** dans le nom.

**Fix** : regex `^[a-z][a-z0-9-]*\.[a-z][a-z0-9-]*@epitech\.eu$` et
migration `0008_email_regex_relax.sql`.

### Bug #2 — « Obligé de refresh avant d'être redirigé sur Discord »

Le routeur Leptos interceptait les `<a>` internes après hydratation.
**Fix** : `rel="external"` sur les liens qui doivent déclencher une
vraie navigation HTTP.

### Bug #3 — Les formulaires d'onboarding renvoyaient une erreur

Les handlers extrayaient un `Json<…>` alors que les `<form>` envoient
du `x-www-form-urlencoded`. **Fix** : négociation de contenu.

### Bug #4 — `/profile` affichait « Pas connecté » même connecté

La prop `me=None` était codée en dur. **Fix** : server function Leptos
lisant le cookie `gc_access`.

## 🐞 Bugs UX

- **#5** Redirection post-OAuth intelligente (`post_login_target`).
- **#6** `/api/auth/logout` accepte GET et POST.
- **#7** Pages `/projects` et `/leaderboard` créées (placeholders).
- **#8** État de connexion visible dans le HUD.
- **#9** `SUPABASE_*` et `GITHUB_WEBHOOK_SECRET` rendus optionnels.
