# Tasking & roadmap — DCS-gRPC-lso

> Ce document ne contient que les arbitrages ouverts, les développements restant à faire, les bugs
> non corrigés et les corrections qui attendent encore une preuve live. L’état courant et les
> contrats détaillés vivent dans [AGENTS.md](AGENTS.md) ; les changements terminés vivent dans
> [CHANGES.md](CHANGES.md). Les récits complets des anciennes sessions de test restent consultables
> avec `git log`/`git show` et ne sont pas reproduits ici. Dernière purge : 10 septembre 2026.

## P0 — disponibilité de la note et restitution pilote

### Achever la réduction des `Grading unavailable`

Les tranches locales sur la restitution graduée, la couverture des observations invalides, les
gates et la résilience événementielle sont implémentées : capture et livraison bufferisées sont
distinguées, le watchdog tient compte de la rétention du ring, le vieux pattern peut être compacté
sans rendre la note indisponible, et le contrat additif expose périmètre, couverture, points et
fallback. Une séquence source invalide
isolée n'est plus bloquante si des voisins valides adjacents prouvent un trou `<=300 ms` hors de tout
bracket de gate ; séries, trous plus longs, gates touchées et bornes indéterminées restent
bloquants. Le corpus humain propre du 8 septembre confirme que la livraison tardive seule ne rend
plus la note indisponible : 23 rapports sur 28 restent `available/full` malgré un p95 de livraison
de 650 à 880 ms et un maximum de 1 030 ms, avec capture continue à 20 Hz et zéro perte lecteur.
Les cinq autres rapports sont `partial` uniquement faute de confirmation DCS de l'arrêt, jamais à
cause de la livraison. Une gate ponctuelle absente peut désormais être remplacée comme preuve de
couverture par deux échantillons continus valides, inbound, chronologiques et espacés d'au plus
300 ms ; sa provenance reste visible. `StreamEvents` est partagé au niveau de la session, se
reconnecte, journalise 512 événements et laisse deux secondes de grâce aux LQM/contacts tardifs.
Une finale reconnaissable sans issue prouvée devient `approach_only` et conserve sa note, sans
points, si sa couverture est complète ; un faux départ sans groove, gate 1/2 ou 1/4 NM ni événement
d'issue reste absent des surfaces pilote. Ces changements et les observations source invalides
doivent encore être revalidés en mission DCS avant clôture globale du chantier.

Fait le 13 septembre 2026 (lignée d'intégration, porté depuis `astra-review`) :

- **Phase B de la preuve d'arrêt sans `WIRE#`.** Politique arrêtée : *une arrestation confirmée par
  une transitoire de crosse complète corrélée à un franchissement de câble, ou par la cinématique
  pont (arrêt relatif au bateau tenu deux secondes), donne un `Recovered` notable à confiance
  `medium`, sans jamais inventer de numéro de brin que la preuve ne porte pas.* Le corpus exigé
  existe désormais : les quatorze passes réelles de `tests/recordings/live_2026-09/` (T-45 et
  F-14B(U), sept traps étiquetés `WIRE#`, un bolter crosse basse, six touch-and-go crosse haute)
  sont rejouées trois fois chacune — telles quelles, sans le message DCS, puis sans le message ni
  les échantillons de crosse. Les sept traps ressortent avec le bon brin par la transitoire de
  crosse, puis `kinematic` sans brin ; aucun bolter ni touch-and-go n'est promu. La signature
  cinématique par vitesse instantanée (`arrest_confirmation.kinematic`) reste diagnostique. Un
  grade DCS sans `WIRE#` reste un fallback d'affichage, jamais des points.

Reste à développer :

1. **Revalider la transitoire de crosse en direct bufferisé.** Les timestamps de crosse drainés par
   lots arrivent avec la latence de livraison (p95 ~700 ms observé), ce qui peut faire échouer la
   corrélation à 200 ms avec le franchissement de câble ; la cinématique pont, fondée sur les
   positions, prend alors le relais. Mesurer sur une session humaine la part de traps confirmés par
   chaque source (`arrest_evidence`), et faire passer les échantillons de crosse par le moteur
   bufferisé si la transitoire échoue systématiquement.
2. **Arrêt sans aucun événement DCS.** Le `Recovered` établi par cinématique seule (ni `Land` ni
   `RunwayTouch`) et sa fenêtre de preuve bornée de 10 s (`POST_ARREST_EVIDENCE_WINDOW_S`) n'ont
   pas encore de fixture live : les quatorze passes portent toutes un `Land`. À couvrir en session.

Contraintes communes : ne pas relever les seuils 300/1 000 ms, ne pas interpoler une longue
coupure, ne pas assimiler les évictions internes du ring à une perte lecteur, et n’accorder aucun
point à un fallback incomplet.

Validation minimale : observation invalide avant/dans/après groove, gate absente mais zone
bracketée, capture commencée tard, LQM absent/tardif/réordonné, fermeture/reconnexion du stream,
faux départ pur et vraie finale `approach_only`. Vérifier JSON, SQLite, board, Discord et PNG.

### Revalider le PNG de pattern des tracks à plusieurs circuits

Le renderer segmente désormais la timeline sur les retournements approche/départ confirmés à
150 m et sur les discontinuités, choisit la branche contenant l’entrée en groove (puis le touchdown
ou la dernière branche en fallback), conserve ses couleurs AoA et atténue les autres sans les
relier. Le JSON expose le nombre de branches, leur sélection et le nombre atténué. Cette logique de
rendu ne ferme aucune track et ne modifie ni télémétrie, ni issue, ni grading.

La revalidation CATOBAR humaine du 8 septembre est acquise sur 28 captures F-14B(U) propres : huit
rendus à deux branches, dix-huit à trois branches et deux à cinq branches. La revue visuelle des
deux cas à cinq branches, ainsi que d'un `GRADE:WO` et de traps avec rollout, confirme que la branche
finale garde ses couleurs, que les circuits antérieurs sont atténués et qu'aucune liaison parasite
n'est tracée. Le défaut historique du cas `g8` est donc clos pour CATOBAR/F-14B(U).

Restent à revalider : pattern compacté jusqu'à sa limite, V/STOL, overhead et waveoff sans LQM. La
suppression complète des faux départs sans preuve reste le chantier P0 distinct ci-dessus.

### Relire sur Discord les PNG au style du site

Le style Ouija Board (en-tête, badge de note, halo du symbole de note, polices intégrées) n'a été vu que
sur les rendus de test locaux (`target/test-charts/`) : cinq ACMI CATOBAR et la passe V/STOL
simulée. À vérifier sur de vraies passes publiées : lisibilité dans l'aperçu Discord, en
particulier sur mobile ; nom de pilote long ou en alphabet non latin ; trace en fragments ; un
`WO`, un `B`, un `C` et un `NC` pour les couleurs du badge ; pattern à plusieurs circuits. Le
temps de rendu (fond peint pixel par pixel et un flou en plus) n'a pas été mesuré en conditions
live.

### Expliquer le retard de livraison bufferisée

La capture source à 20 Hz et la continuité du lecteur ont été confirmées sur le corpus humain
`-vv` du 7 septembre, alors que la livraison restait tardive (p95 690–830 ms, max 870–1 020 ms).
Les évictions du ring ne constituent pas une perte lecteur. La cause du retard reste inconnue. Un
indice, sur le serveur local avec des avions de l'IA (28-29 décembre 2026, `-vv`) : le retard croît
avec le nombre de passes enregistrées ensemble. p95 de 90 à 100 ms pour une passe seule, 190 à
300 ms pour deux (l'appel de lecture lui-même passant de 40 à 230-300 ms), 1 070 ms et 3 000 ms au
plus pour la seule passe observée avec trois ; jamais de perte ni de trou de capture. Le retard a
déjà coïncidé, avant la séparation de ces métriques, avec un gap agrégé supérieur à 1 000 ms qui a
rendu une note indisponible sur un autre run.

À faire :

- mesurer CPU, mémoire, tick DCS, débit disque et files côté serveur dédié pendant un run humain ;
- comparer le même scénario avec et sans traces `-vv`, et avec une, deux puis trois passes
  enregistrées ensemble ;
- isoler la lecture bufferisée dans une tâche de drain continu vers une queue locale bornée si la
  mesure montre que les autres RPC ou traitements LSO retardent encore l’acquisition ;
- ne modifier ni la politique unary ni les seuils de fraîcheur sans nouvelle preuve.

## P1 — bugs et arbitrages fonctionnels

### Bugs confirmés restant à corriger

Corrigés le 13 septembre 2026 (findings F03, F05 et F17 de la revue du 12 septembre) : le
doublon `Land` V/STOL est rejeté avant toute mutation de la preuve de spot ; les valeurs non
finies sont rejetées à chaque frontière d'acquisition (`non_finite_value`) et un échantillon
invalide n'alimente plus que la qualité télémétrie, jamais la géométrie ni le verdict ; un AoA
inconnu est peint en gris neutre et non plus en « Slow ». Deux tests de simulation qui faisaient
avancer le verdict avec des échantillons invalides (horloge porte-avions figée à zéro) ont été
corrigés en conséquence.

- **Fin de génération sans jointure des recorders.** Depuis le 13 septembre, Ctrl-C ferme le
  flux fusionné du recorder, finalise la passe en cours et `lso run` attend jusqu'à 30 s les
  tâches actives. En revanche une fin de génération sur erreur fatale (perte du stream, retry de
  `run`) appelle toujours `abort_all` sur le registre sans attendre : une passe en cours à cet
  instant est perdue. Remplacer l'abort par une fin de flux + jointure bornée comme pour Ctrl-C
  (finding F01, seconde moitié).
- **Lissage de la position du porte-avions, à réexaminer (CATOBAR et V/STOL).** Le lissage
  (`CARRIER_POS_SMOOTH_ALPHA`, `src/track.rs`) répond à une position brute qui avancerait par
  paliers d'environ 1,4 s. Sur les 218 rapports locaux exploitables elle avance sans palier, et la
  position lissée retarde de 1,5 à 3,6 m en bufferisé, de 5 à 20 m en unary. Ce retard décale la
  distance et, sur une piste oblique, le lineup. Le retirer peut
  changer des notes CATOBAR : mesurer l'effet sur les rapports locaux, puis décider.
- **Roll-out Case I armé sur un passage bas à grande vitesse.** Sur la fixture live
  `f14bu_hookup_3`, le détecteur de groove a latché une entrée à 1 095 m, lineup 18°, pendant un
  passage au-dessus du bateau à ~185 m/s (360 kt) et 215 ft, 150 s avant la vraie approche ; la
  tentative s'est fermée en `WaveoffUnknown` au franchissement de l'axe. En direct un nouveau
  recorder reprend l'approche réelle (le rejeu fait de même depuis le 13 septembre), mais ce faux
  rapport de tentative est publié. Ajouter au roll-out une garde de vitesse sol / d'altitude et
  vérifier les treize autres fixtures, sans toucher aux seuils de notation.
- **`baseline_manifest` perdu.** Un manifeste valide est accepté au démarrage mais ressort
  entièrement `null` dans `RecoveryReport`. Corriger sa propagation depuis `run.rs`. Décider aussi
  s’il doit être horodaté ou rechargé à chaque nouvelle session DCS pour suivre un changement de
  mission. Ajouter un test de bout en bout jusqu’au JSON.
- **Observabilité des opérations.** Ajouter au niveau INFO la fin de génération, la première
  reconnexion échouée, puis une ligne synthétique par insertion SQLite et publication Discord.
- **Contrat JSON incohérent.** Uniformiser `datums[].alt` actuellement clampé à zéro et
  `trajectory_deviations[].alt_m` non clampé. Renommer ou documenter additivement `aircraft_id`, qui
  est un index de type et non un ID d’unité, sans casser le schema-v3.
- **Scripts de déploiement locaux.** `run-live*.ps1` est désormais ignoré par git et
  `docs/ADMIN_GUIDE.md` (13 septembre) fixe la référence : webhook lu depuis l'environnement,
  release serveur `v0.10.0` avec `recoveryTelemetry.enabled`. Depuis le 26 octobre 2026 le
  script passe `--log-dir`/`--log-max-files` au binaire au lieu de `Tee-Object` (question UTF-8
  close). Reste à rendre le script lui-même autonome hors du poste de développement (manifeste
  optionnel ou livré, `$lsoRoot` réellement utilisé), déployer cette version du script et du
  binaire sur le serveur dédié et vérifier la première rotation à minuit UTC, et inspecter avec
  `sqlite3` la base `Records` qui mélange deux lignées de schéma avant de faire confiance au board.

### Externaliser les seuils `PROJECT-DERIVED`

Le socle est en place : [lso.toml](lso.toml) est lu au démarrage (`--config`, sinon à côté de
`lso.exe`), chaque passe garde et publie la configuration qui l'a notée, et `grade-ab` compare un
fichier d'essai aux valeurs compilées. Les réglages existants sont `corrections.benefit_of_doubt_at_touchdown`,
`aoa.cap_at_ok_parentheses` (éteint par défaut), les tailles d'écart de pente et de lineup
(`small_deg`/`moderate_deg`/`gross_deg`), `aoa.gross_deg`, les quatre délais de correction
(`corrections.deadlines`), les limites du Cut et de `_OK_` (`cut`, `perfect`), les durées minimales
d'AoA et les amplitudes d'oscillation. Ce socle n'a jamais tourné en mission live : vérifier au premier
déploiement la ligne de démarrage « grading configuration », le bloc `grading_config` d'un rapport
et les colonnes `grading_profile`/`grading_config_sha256` de la base.

Reste à faire :

- externaliser, par petits lots et seulement si un besoin apparaît, détection de groove,
  grading V/STOL, seuil de tendance et, dans des sections avancées, outcomes/estimation de brin ; les leviers
  qui déplacent le plus de notes sur le corpus local sont la colonne des 150 derniers mètres,
  l'AoA et les écarts encore ouverts au toucher ;
- garder compilés les invariants de télémétrie, distances de gates, géométries, capacités mémoire,
  isolation et règles de sécurité ;
- recueillir les retours des pilotes sur la page de réglages
  ([tools/reglages-lso.html](tools/reglages-lso.html)) ;
- essayer la page sur le dossier de production dans Chrome ou Edge : relier le dossier, enregistrer,
  relancer LSO et vérifier que l'état passe de « Relance LSO » à « LSO utilise ces réglages ». Le
  sélecteur de dossier du navigateur et l'écriture dans un vrai dossier n'ont pas pu être
  automatisés, et le témoin `lso.status.json` n'a pas tourné avec le script de lancement de
  production ;
- refuser, pour chaque nouveau réglage numérique, valeurs non finies et ordres incohérents ;
- faire accepter à `groove-ab` une configuration dès qu'un réglage de détection de groove existe ;
- exprimer en secondes les gardes aujourd'hui comptées en échantillons (un écart compte ou se
  referme après 2 mesures, une correction est stable après 2 mesures), avec 0,1 s par défaut, soit
  la valeur actuelle à 20 Hz. Décision du 20 décembre 2026 : ne pas changer ces valeurs ; un essai
  à 0,25 s et 0,5 s sur 110 passes locales ne déplace que 1 à 4 notes, dans les deux sens.

Toute modification réelle de seuil devra être revalidée sur corpus (`grade-ab --config`) puis en
mission selon sa portée. Couper `benefit_of_doubt_at_touchdown` fait passer 23 des 110 passes
locales de `(OK)` à `--` et n'en améliore aucune. Ces 110 passes comptent 26 passes IA ; sur les
84 passes humaines, couper ce réglage en fait baisser 23, et allumer `cap_at_ok_parentheses` en fait
monter 12 de `--` à `(OK)` (1 `OK`, 63 `(OK)`, 20 `--`). Filtrer les passes par `pilot_kind` avant
toute calibration. Les deux tiers des passes humaines viennent d'un seul pilote.

Décision ouverte : allumer ou non `cap_at_ok_parentheses` en production. Le commentaire AoA du LSO
DCS ne peut pas trancher : il n'existe qu'au début de l'approche (`X`) et, sur 19 passes humaines
comparables, il va dans le même sens que LSO 6 fois et dans le sens opposé 7 fois. Un interrupteur
« petit écart RAMP reste `OK` » a été essayé et écarté pour l'instant : 3 passes changées.

Effet mesuré des tailles d'écart sur les 84 passes humaines (aujourd'hui 1 `OK`, 51 `(OK)`,
32 `--`) : pente élargie de 20 % → 2/51/31 ; lineup élargi de 20 % → 2/56/26 ; les deux → 3/56/25 ;
`aoa.gross_deg = 3.0` → 1/60/23 ; les trois → 3/66/15. Délais de correction allongés de moitié ou doublés → 3/52/29 ; sans limite de
délai → 4/51/29 ; divisés par deux → 1/46/37. Aucune valeur n'est retenue.

Limites du Cut, sur les mêmes sessions humaines (2 `C` aujourd'hui) : pente basse à 2,0° → 4 `C`, à
1,5° → 8 ; sink rate à 6 m/s → 15 ; gîte à 15° → 2 ; toutes au plus souple → 0. Élargir `_OK_` au
maximum n'en crée aucun : un écart noté l'exclut avant. Seules 10 des 84 passes humaines ont un
groove de 15 à 18 s (médiane 20 s, 55 au-dessus de 18 s) : à regarder avant de juger `_OK_`.

### Calibration du grading et de la géométrie

- **Cut prioritaire sur le bolter — à revalider live.** Depuis le 20 décembre 2026 un bolter
  CATOBAR précédé d'une approche dangereuse (mêmes trois critères que le Cut) est noté `C`,
  0 point, au lieu de `B`. Vérifié par tests et sur un rapport enregistré ; reste à observer en
  mission, sur les surfaces pilote, une issue `Bolter` portant la note `C`.
- **Lineup et pente près du pont — correction du 26 octobre 2026 à revalider live.** La
  référence lineup de 150 m (12 septembre) et la mise à l'échelle à 100 m de la politique
  `CONVENTION` (16 septembre) se doublaient : l'erreur latérale était divisée par `150/x` dans les
  100 derniers mètres et l'erreur de hauteur par `75/x` sous 75 m, ce qui rendait le classificateur
  presque aveugle aux brins (pass Case III du 25 octobre : 4,1 m à droite lus 0,16°, DCS `_LRIW_`
  gross). Corrigé sur `fix/near-deck-lineup-rescaling` (option B : lineup gardé à la référence
  fixe 150 m, pente ramenée à 100 m après inversion du 75 m). Reste : revalider en mission avec
  vérité LSO qu'un écart latéral réel de 3 à 5 m aux brins produit bien un épisode lineup non
  corrigé au RAMP, et que les passes propres restent `OK`.
- **Sévérité du lineup aux brins : bandes 2,6/5,2/7,9 m contre le « gross » DCS.** Avec la
  référence 150 m, 4,1 m à droite aux brins est « petit » pour LSO alors que le LSO DCS l'a marqué
  gross et a coupé la passe (`_LRIW_`, 25 octobre 2026). LSO n'a pas de Cut lineup (seuls pente
  `< −2,5°`, taux de chute `>= 8 m/s` et gîte `>= 30°` coupent). Décider, avec un corpus noté par
  LSO humain, si les bandes lineup du RAMP doivent se resserrer (option A : 1,75/3,5/5,2 m à
  100 m) et si un « landed right/left in the wires » gross doit devenir un Cut.
- **Classificateur CATOBAR v7.** Confronter les zones START/MIDDLE/IN CLOSE/RAMP et leur partage
  tôt/tard, les huit lignes de la table de convention (`convention_effective_severity`), les
  bandes GS/lineup/AoA dont le palier AoA « gros » à 2,0° tenu 1,0 s, la persistance AoA de 1,0 s,
  les délais post-pic 3,0/2,5/1,5/0,75 s, la stabilisation sur deux samples, l'erreur AoA
  normalisée à OnSpeed, la tendance 4 s à 0,075°/s et l'oscillation 2×0,3° (2×1,0° en AoA) à des
  appréciations synchronisées de LSO humains sur F/A-18C, F-14 et T-45. Chercher explicitement les
  corrections récompensées à tort, les épisodes séparés par un bref retour dans la bande neutre,
  les surcorrections passant par zéro et les égalités entre axes/zones. Aucune case de la table ni
  aucun seuil de cette version n'est validé opérationnellement.
- **Temps de groove et `_OK_`.** Les corpus disponibles donnent des durées tantôt sous 15 s, tantôt
  au-dessus de 18 s, et aucun `_OK_` live. Déterminer si l’entrée physique par roll-out, la géométrie du
  pattern, le type avion ou la fenêtre 15–18 s expliquent cet échec. La fenêtre est `OFFICIAL`, la
  bande d’amplitude est `PROJECT-DERIVED` ; ne pas les confondre. Vérifier séparément T-45 et
  F-14/F-18 avant promotion.
- **Cut sink-rate/bank.** Quatre observations humaines `TMRDAR` suggèrent que 8,0 m/s et/ou trois
  samples consécutifs sont trop permissifs. Arbitrer seulement après un corpus avec vérité LSO,
  vents forts et corrections tardives. Vérifier que `dangerous_sink_rate_or_bank` ne s’applique
  jamais à un waveoff/survol sans toucher. La gîte de 30° reste elle aussi à valider.
- **AoA géométrique.** Construire un comparateur ancienne/nouvelle formule pour distinguer le déclin
  progressif observé dans le groove de l’artefact ponctuel à hauteur de pont. Le v6 ne pénalise
  l'AoA que lorsque la référence de vent est établie, mais cette condition ne transforme pas
  l'estimation géométrique en mesure cockpit : vérifier les faux épisodes par type avant promotion.
  Échantillon propre à exploiter : le straight-in Case III du 25 octobre 2026 (F-14B(U), référence
  de vent établie, `Weather/LSO-20261025-214406-…json`), où LSO mesure Fast (IM un peu, IC modéré)
  et High (AR un peu) alors que le LSO DCS écrit `_SLOX_` (Slow au début) et note `---` : signe
  opposé sur le même axe, à expliquer avant toute promotion de l'AoA. Second échantillon le même
  soir, autre pilote (`LSO-20261025-224804-…`) : DCS `SLOX`, LSO Fast IM/IC puis Slow AR.

### Corrections implémentées qui attendent encore une preuve live suffisante

- **Référence de vent près du niveau mer.** Diagnostiqué côté `../DCS-gRPC` (`src/rpc/atmosphere.rs`) :
  `180°/0,0 m/s` est la traduction fidèle d'un vecteur vent DCS `(0,0)`, pas un bug de calcul du
  fork ni de LSO — le moteur DCS lui-même renvoie intermittemment un vecteur nul près du niveau de
  la mer, et cette sortie est mathématiquement indiscernable d'un vrai vent calme (aucun rejet
  possible à l'aveugle sur la seule valeur). Chaque appel `GetWind` (probe basse d'entrée en
  groove, requête de fin de tentative) est désormais retenté une seule fois — jamais en boucle —
  s'il reproduit exactement cette sentinelle. Si la probe basse reste suspecte après retry, la
  référence AoA réutilise la valeur de la probe haute (restée cohérente sur tout le corpus revu)
  pour les deux points d'interpolation ; la requête de fin de tentative retombe sur cette même
  probe haute si elle est encore suspecte après son propre retry. `wind_reference_probes.low`
  continue toujours d'exposer la lecture brute réellement observée (jamais falsifiée) et
  `wind_reference_probes.low_reading_overridden_by_high`/`wind_reading_is_groove_entry_fallback`
  signalent chaque repli dans le JSON. Reste à revalider en mission live qu'une nouvelle occurrence
  de la sentinelle déclenche bien ce repli (le corpus du 8 septembre, utilisé pour concevoir ce
  correctif, ne peut pas servir de revalidation puisqu'il l'a précédé).
- **Segmentation `GRADE:WO`, cas consécutif restant.** Le corpus propre du 8 septembre valide la
  fermeture et l'absence de contamination pour `WO -> trois T&G -> WIRE# 2` : chaque tentative a
  son rapport, le WO et le trap n'acceptent chacun qu'un LQM et les passes intermédiaires sont
  conservées. Il reste à exercer deux `GRADE:WO` consécutifs avant un trap (`WO -> WO -> WIRE# 2`),
  seul cas de la séquence déterministe qui n'est pas présent dans ce corpus.
- **Attribution des observations invalides.** Reproduire une livraison tardive avant/dans/après le
  segment noté et vérifier statut source, séquence, tick, bornes, effet de verdict et absence de faux
  `TimeWentBackwards`. Couvrir en particulier l'erreur isolée dans/hors groove, une série, une gate
  touchée et un temps source manquant bornable/non bornable.
- **Cut et couverture incomplète.** Le contrat gradué conserve déjà un `C` mesuré comme évaluation
  partielle au lieu de l'écraser par `NC`, mais n'attribue aucun point et marque la disponibilité
  technique incomplète. Ne promouvoir ce Cut en verdict techniquement disponible qu'après avoir
  conservé assez d'identité source dans la trajectoire pour prouver qu'une observation invalide ne
  coupe pas la série de samples qui établit le Cut et qu'aucune donnée manquante ne peut changer
  l'issue ; aucun changement de règle de grading n'est inclus dans la tranche courante.
- **Estimation Rust du brin.** Sur traps isolés et vérité indépendante, vérifier
  `arrest_deceleration_onset_time`, la corrélation via onset et la fenêtre de 1,2 s. Couvrir les
  câbles 1–4, plusieurs pilotes/types, bolter/T&G et absence de LQM ; le replay ACMI ne peuple pas
  `plane.velocity` et ne peut pas valider ce chemin. Observé avec des F/A-18C de l'IA (cinq traps,
  28-29 décembre 2026) : aucun brin nommé, parce que le contact DCS précède de 10 à 30 ms l'onset de
  décélération alors que la règle exige qu'il le suive. Le brin DCS y est chaque fois le dernier
  franchi avant le contact (174 à 207 ms avant), et non le premier dans la fenêtre de 1,2 s : à
  vérifier avec des pilotes humains avant de toucher à la règle. La note n'en dépend pas.
- **Couverture continue de la finale CATOBAR — non revalidée en mission live.** Les portes ne
  décident plus de l'éligibilité quand une trajectoire existe (`catobar_final_coverage`) : la
  trajectoire doit atteindre 463 m sans intervalle de plus de 300 ms. Aucune note locale ne change
  (454 rapports, aucun intervalle de plus de 300 ms observé). À vérifier en session : qu'aucune
  passe humaine ne soit refusée pour `capture_gap_over_300_ms`, notamment en source `unary`, et
  faire revoir humainement les écarts de base/finale des entrées en groove tardives (sous 1/2 NM,
  35 des 134 trajectoires locales) pour vérifier que la règle ne masque pas une situation
  dangereuse.
- **Bolter et survol.** Valider le plafond 50 ft, la preuve de contact géométrique à 1,0 m et le
  refus d’un bolter contredit par `GRADE:WO`, notamment sur bolter léger, survol bas et rebond.
- **Crosse F-14.** Vérifier l’offset vertical `+1,0 m` et le gel de lecture au premier contact sur
  F-14A/F-14B ; effectuer une nouvelle mesure ModelViewer2 pour remplacer l’offset empirique.
- **Entrée Case I par roll-out.** La machine à états et le rejeu hors ligne sont implémentés, mais
  aucune mission live ne les a encore exercés. Revalider avec plusieurs pilotes et F/A-18C,
  F-14A/B/B(U), T-45, avec sorties nominales, undershoots restant à bâbord, overshoots traversant
  rapidement l'axe, route imparfaite, oscillation de gîte autour de 10°, corrections tardives,
  vent de travers, waveoff puis nouveau circuit et tracks multi-circuits. Vérifier explicitement
  absence de déclenchement sur initial, break, vent arrière, survol, départ catapulte, ailes à plat
  outbound et straight-in Case II/III. Comparer l'instant observé par un LSO humain au
  `rollout_started_at_dcs`/`timestamp_dcs`, sans desserrer 300 ms/0,75 s pour forcer une durée de
  15–18 s. V/STOL doit rester inchangé.
- **Tranche graduée du P0.** Revalider les nouveaux périmètres/fallbacks sur toutes les causes de
  complétude et sur les quatre surfaces pilote avant de considérer le contrat stabilisé.

## P2 — robustesse, performance et travaux différables

- **Armer moins de faux départs.** L’enveloppe 3,5 NM/1 100 ft capture initial, break et vent arrière
  chez humains comme IA. Étudier une tendance d’altitude décroissante et un cooldown après présence
  sur le pont, sans ajouter de filtre de cap/hémisphère qui exclurait un vrai overhead. Mesurer le
  coût et conserver le motif d’abandon en INFO.
- **Reconnexion de session.** Ajouter un backoff progressif pendant pause/rechargement de mission,
  tout en conservant une première erreur visible et une reprise rapide.
- **Sampler de crosse.** Expliquer les nombreuses annulations RPC sans `deadline_exceeded`. Ne
  l’activer seulement pendant groove/dernier quart qu’après mesure du warm-up et preuve que les
  transitions utiles ne sont pas perdues. Conserver son indépendance du collecteur position.
- **Taille des rapports.** Mesurer `datums` et le ring hook de 2 048 entrées sur de longues tracks.
  Toute compaction pré-groove doit garder transitions, erreurs et warm-up.
- **Délai touchdown → publication.** Localiser dans `record_recovery.rs` le délai d’environ 10 s du
  chemin `Arrested` contre environ 2 s pour T&G/bolter, puis réduire seulement la part qui n’est pas
  requise pour confirmer l’issue.
- **Mémoire de `DCS_server`.** Refaire une mesure longue sur mission et charge constantes dès le
  démarrage du serveur ; la hausse observée sur une mission dynamique n’est pas attribuable à LSO.
- **Cadence adaptative pré-groove.** Décision toujours ouverte. Utiliser `cadence-ab` sur un corpus
  non déjà sous-échantillonné ; une première expérience a invalidé deux portes 3/4 NM. Ne promouvoir
  aucun 100/200 ms sans A/B live.
- **Message protobuf compact `RecoveryTelemetry`.** Changement additif à mener séparément dans les
  deux dépôts avec régénération des stubs ; non entamé.
- **Charge cible.** Aucune preuve pour 40 joueurs/deux navires, trois porte-avions ou l’impact sur le
  tick/FPS DCS. Mesurer avant toute optimisation de cache, déduplication RPC ou `StreamUnits`.

## V/STOL et périmètres encore non validés

- Vérifier en direct la sémantique `Land`/`RunwayTouch`/LQM sur AV-8B/Tarawa.
- Capturer VL, RVL, rebond/double contact, T&G et go-around réels ; définir ensuite, sans transposer
  automatiquement CATOBAR, les règles encore manquantes.
- Calibrer en mission l’occupation exacte du spot 7.5. Les spots 7 et 8 restent inactifs jusqu’à une
  calibration dédiée.
- Exercer la politique de skew 100/300 ms avec un porte-avions en virage et en accélération.
- Aucun rapport ni ACMI d'un pilote humain en AV-8B dans les corpus locaux : garder l'ACMI et le
  JSON de la première session humaine pour en faire des fixtures. La seule passe humaine connue
  (13 septembre 2026, `NC`, santé télémétrie rouge) n'a pas été analysée. Les seuls rapports
  AV-8B locaux viennent de l'IA (capture du 21 décembre 2026, plus bas).

**Chantier approuvé le 20 décembre 2026 : notation V/STOL par phases sur la télémétrie continue.**
Le V/STOL réutilise le moteur d'épisodes CATOBAR (écart, pic, qualité de correction, barème de
convention, pire épisode) avec ses propres réglages, sur trois phases : approche (du roll-out à
l'arrivée par le travers du spot, pente et lineup), stationnaire à bâbord (hauteur contre 120 ft,
position avant/arrière, distance au navire, en mètres) et rapprochement puis posé (hauteur de la
translation, régularité, taux de descente, dérive au toucher, distance au spot). Aucune AoA.

1. **Enregistrer, sans effet sur la note : codé, exercé une fois sur des AV-8B de l'IA, jamais par
   un pilote humain.** Série et phases dans le
   bloc JSON `vstol_phases` (`src/vstol_phases.rs`, décrit dans [AGENTS.md](AGENTS.md)), vérifiées
   sur la seule simulation. Affichage codé : une ligne par phase sur Discord et le PNG, sans
   symbole de note, et un tracé vu de dessus de l'arrivée en vol lent au toucher sur le PNG ; rien
   en SQLite avant que l'étape 3 ait choisi les mesures notées. Vérifié sur la simulation et sur le
   rejeu d'un ACMI de l'IA ; jamais vu sur un vrai Discord ni sur un vol humain, dont il faudra
   relire le PNG.
2. **Voler quelques passes AV-8B/Tarawa réelles** et en garder ACMI et JSON comme fixtures. Le JSON
   est la pièce indispensable : l'ACMI ne porte aucune vitesse, donc aucune phase ne s'y rejoue.
   À capturer, en source bufferisée, avec le déroulé prévu écrit avant le vol :
   - au moins trois passes Case 1 normales, arrêt net par le travers, « tenir 5 s », translation,
     posé ; une avec translation autorisée avant l'arrêt ;
   - une passe par écart voulu : stationnaire trop haut, dérive pendant la translation, descente
     entamée pendant la translation, posé dur, nez dans le vent ;
   - un posé roulé, une remise de gaz depuis le stationnaire, un rebond ;
   - un navire en virage et un navire arrêté, pour la vitesse relative (la rotation du navire n'en
     est pas retirée).
   À lire dans ces rapports : `relative_velocity_status = measured` ; `absent_phases` ; bornes des
   phases contre la vidéo ou la bande ; hauteur du pont et des roues au repos
   (`height_above_deck_m` proche de 0) ; heure de l'événement `Land` contre `contact_time_dcs` ;
   `series_skipped_*` et `max_sample_gap_s` ; taille du JSON. Les seuils de `criteria` ne sont
   réglés que sur la simulation : les corriger sur ces vols avant l'étape 3.
3. **Notation par épisodes : en production depuis `project-derived-v8` (décision du
   21 décembre 2026), avant tout vol humain.** Note, points et raison viennent de
   `vstol_assessment` ; l'ancienne note des portes reste dans `vstol_gate_grade` (voir AGENTS.md,
   « Notation V/STOL par épisodes »). Exercée sur la simulation et, recalculée, sur les 41
   rapports IA écrits en v7 ; en direct par un binaire v8 sur quatre posés de l'IA le 28 décembre
   2026 (JSON, SQLite et PNG concordants, toutes les passes `--` pour un posé loin du spot) ;
   jamais sur un vol humain, ni vue sur un vrai Discord. Reste, avec les vols de l'étape 2 :
   vérifier la note et les points sur Discord, et la cause `insufficient_coverage` en direct sur
   les quatre surfaces ; faire afficher par la page LSO du site la colonne `grade_reason` de
   `lso.db` (`lso_notes` ne cite que le groove, alors que c'est souvent le posé qui décide) ; régler les seuils en comparant
   `vstol_assessment` et `vstol_gate_grade` (tailles des phases en mètres, lectures du toucher,
   Cut à 5 m/s, délais des phases, critères de `vstol_phases`) ; section V/STOL de `lso.toml` et
   de la page de réglages ; notice pilote V/STOL. La correction de la référence de toucher et la
   recalibration du spot restent hors de ce chantier.

Points ouverts de la notation par épisodes, passée en production sans les trancher :

- **Finale au-dessus de 500 ft : notée `--`, vue sur la seule simulation.** Restent : une finale de
  circuit au-dessus de 600 ft, où aucun roll-out n'est reconnu, sort toujours `NC` ; sans événement
  de toucher DCS, une finale jamais descendue sous 300 ft n'a pas de toucher de repli et n'est pas
  publiée.
- **Groove qui repasse au-dessus de 500 ft.** Les échantillons au-dessus de 500 ft étant écartés,
  un avion qui y remonte plus de 0,3 s puis redescend laisse un trou dans la série : la passe perd
  ses points pour `capture_gap_over_300_ms`, alors que rien n'a manqué à la capture (constaté sur une
  série simulée ; aucun rapport local n'est touché). La pente passe 500 ft vers 1,2 NM du spot :
  un groove plus long, volé juste, est exposé.
- **Échantillons de circuit espacés.** Avant la zone notée de production (3/4 NM et 500 ft), un
  `datum` sur quatre est gardé : 0,2 s à 20 Hz en source bufferisée, mais 0,4 s en unary à
  10 Hz, où un roll-out au-delà de 3/4 NM ne serait ni confirmé ni couvert.
- **Pente près du travers.** Sous 100 m, un écart de pente est mesuré en hauteur à 100 m : 0,87 m
  suffit pour un petit écart, ce qui peut être serré pour un avion qui ralentit vers le
  stationnaire.
- **Stationnaire non reconnu.** Un stationnaire trop agité pour les critères de `hover_abeam`
  n'est pas noté du tout (simulation : 15 m d'aller-retour en 8 s).
- **Distance au spot et référence de toucher.** Sur la simulation, un nez décalé de 20° lit 1,2 m
  du spot à cause du décalage latéral de `AV8B.landing_reference` (point plus bas) : cette passe
  perd `_OK_`.
- **Anciens rapports IA.** Les cinq posés de la capture `20261221-150734` sortent `C` : leur
  lecture de contact, faite par un binaire antérieur au datage à l'arrivée sur le pont, mesure la
  traversée du pont (13 m/s).

Garde CATOBAR à chaque étape : tests complets verts et `grade-ab` sans aucune note changée sur les
rapports CATOBAR locaux.

Constats de la simulation Case 1 du 20 décembre 2026 (`src/vstol_simulation.rs`, géométrie
supposée, à confronter à un vol réel avant toute décision) :

- **Référence de toucher AV-8B — bug probable, à vérifier.** `AV8B.landing_reference` porte ses
  3,43 m sur l'axe latéral du repère avion (z est l'axe avant), alors qu'elle vise le poste
  pilote. Si le spot 7.5 a été calibré avec ce même décalage, un posé aligné sur le navire se lit
  juste et un posé au cap décalé se lit faux (de l'ordre de 0,85 m à 10° d'écart, par le calcul).
  Corriger exige de recalibrer le spot en mission : ne pas toucher à l'un sans l'autre.

Constats de la capture IA du 21 décembre 2026 : serveur local DCS 2.9.34.31370, DCS-gRPC 0.10.0,
binaire du working tree dirty après le commit `3fa260f`, source bufferisée à 20 Hz, `--ki`. Deux
Tarawa : l'un face au vent à 13 kt, l'autre à 6 kt avec le vent par le travers bâbord. Dix AV-8B
de l'IA apparus en vol, huit rapports. Fichiers dans `.ignore/vstol-ia/` : mission, script,
rapports et Tacview complet du serveur. Comportement de l'IA DCS, pas d'un pilote : aucun seuil de
notation ne s'en tire. Le corpus étant sous `.ignore/`, il entre désormais dans `grade-ab .ignore`.

- **Toucher V/STOL sans événement DCS — corrigé, revalidé avec l'IA seulement.** Sur huit posés
  constatés, deux seulement ont émis `Land`/`RunwayTouch`, et dans ces deux cas l'avion était
  passé 7 à 8 m sous le pont (origine à 13,8 m MSL, contre 21,9 m pour un AV-8B posé). Un toucher
  de repli lit désormais le posé sur le pont (voir AGENTS.md, « Toucher V/STOL »). Mission rejouée
  le même jour avec le binaire du commit `c30179c` (`captures/20261221-150734/`, même serveur,
  même DLL/Lua, même mission, garde posée dès le départ) : DCS n'a émis aucun événement de toucher
  sur huit posés ; les cinq posés du navire A sont lus `Recovered` par le repli (`--`, 2,0 points,
  spot D à 144-148 m en avant du spot 7.5) et l'enregistrement s'arrête 10 s après le contact ;
  les quatre passes du navire B restent fermées en `WO?` avant le posé (point plus bas). Reste à
  vérifier avec un pilote humain, dont les événements et la hauteur au repos peuvent différer :
  bande de 0,2 m, 2 s et 1 m sont réglés sur l'IA seule.
- **Contact d'un posé IA daté à l'arrivée sur le pont — corrigé, revalidé avec l'IA seulement.** Dans
  les posés avec événement, l'origine descend à 3-5 m/s sous le pont dans la dernière seconde ;
  dans les posés sans événement, elle traverse le pont et tombe 44 à 53 m dessous en 6 à 10 s,
  puis l'avion est replacé sur le pont, toutes vitesses relatives et cap relatif exactement nuls.
  Le contact est désormais daté à l'arrivée sur le pont, que le toucher vienne du repli ou d'un
  événement reçu pendant la chute (`vstol_phases` seulement dans ce dernier cas, où
  `touchdown_time_dcs` reste l'heure de l'événement). Rejoué sur les ACMI des deux captures, les
  huit posés du navire A sont datés 6 à 10 s avant la remise sur le pont ; en direct au troisième
  essai (`captures/20261221-162649/`, commit `1589ddf`), les cinq posés du navire A le sont aussi,
  deux sans événement (8 s avant la remise sur le pont) et trois avec un événement reçu sous le
  pont (3 à 5 s avant lui) ; au cinquième essai (`captures/20261221-184019/`, commit `f5483cf`),
  les huit posés des deux navires le sont aussi. Un pilote humain ne devrait pas traverser le
  pont.
- **Clôture en remise de gaz pendant un stationnaire loin du spot — corrigé, revalidé avec l'IA
  seulement.** Avec le vent par le travers, l'IA, nez au vent (jusqu'à 57° de cap relatif), dérive
  vers l'avant et à bâbord à ~15 m au-dessus du pont, à 2-3,5 m/s ; à plus de 150 m du point de
  toucher, la track se fermait en `WO?` avant le posé (quatre passes sur quatre au second essai).
  La règle de départ est désormais suspendue tant que l'avion reste lent, bas et près du spot
  (voir AGENTS.md, « Maintien près du pont V/STOL »). Au troisième essai, avec une limite de
  300 m, les quatre passes B ont tenu au-delà de 150 m puis ont été fermées au passage des 300 m :
  le Tacview du serveur montre l'IA dériver jusqu'à environ 420 m du spot, 7 m au-dessus du pont
  et 1,5 m/s, avant de revenir se poser. Au quatrième essai, avec 600 m, les trois passes B qui se
  sont posées ont été fermées quand l'IA est revenue d'un bond vers le pont (59 m/s relatifs en
  un échantillon depuis environ 365 m à bâbord). Un avion bas et proche qui se rapproche du spot
  n'est désormais plus lu comme partant, quelle que soit sa vitesse. Au cinquième essai
  (`captures/20261221-184019/`, commit `f5483cf`), les trois passes B qui se sont posées sont
  `Recovered` (`--`, 2,0 points, spot D à 141 m), et une quatrième, encore en stationnaire au-dessus
  du pont à la fin de la mission, restait suivie. Reste à confronter les seuils (10 m/s, 60 m,
  600 m) à un pilote humain, et à voir combien de temps un stationnaire prolongé garde la passe
  ouverte.
- **Phases ancrées sur le spot 7.5.** L'IA arrive tout droit sur une ligne 27 à 37 m à bâbord du
  spot, quelle que soit sa position d'apparition, remonte jusqu'à 110-155 m en avant du spot
  7.5, y ralentit sous ~2,5 m/s à ~53 ft, fait une translation de ~20 m vers tribord puis une
  descente verticale de 35 à 45 s. Stationnaire et translation existent, mais par le travers
  d'un spot avant : `hover_abeam` et `cross` sont déclarés absents. Ancrer les phases sur le
  point de toucher réel ou sur le spot le plus proche est à décider. D'après l'utilisateur (de
  mémoire), les pilotes humains posent à tour de rôle sur le spot 7.5 : l'ancrage actuel leur
  correspond, et seul le posé de l'IA sur un spot avant le met en défaut. À confirmer au premier
  vol humain avant de changer quoi que ce soit.
- **Bon fonctionnement constaté** : 0 échantillon invalide ou extrapolé, écart de capture maximal
  50 ms, `relative_velocity_status = measured`, séries de 1 800 à 5 600 échantillons ;
  `GetWind` a renvoyé la sentinelle `180°/0,0 m/s` sur la probe basse et en fin de tentative,
  retry compris.

Repères documentaires pour ces arbitrages (recherche du 20 décembre 2026). Aucune source publique
ne chiffre une tolérance de notation V/STOL : la doctrine est qualitative, les seuls chiffres
trouvés viennent du script MOOSE `Ops.Airboss`, qui est un précédent logiciel et non une doctrine.

- **Doctrine (NAVAIR 00-80T-111, juillet 2004, seule édition trouvée en ligne).** Les phases X, IM
  et IC sont les trois tiers de la pente, pas des distances fixes ; s'y ajoutent le cross (du
  travers jusqu'au-dessus du spot) et le stationnaire. `OK` souligné = passe parfaite, `OK` = écarts
  raisonnables bien corrigés, `(OK)` = écarts raisonnables, `--` = sous la moyenne mais sûre, `C` =
  écarts dangereux après le point de waveoff. §6.3 : palier à 300-350 ft dans le groove puis
  interception de la pente à 3° ; arrêt contrôlé par le travers du spot à 120 ft ; pas de cross
  avant « Cleared to cross » ; cross en palier à 50 ft au-dessus du pont ; tête du pilote au-dessus
  du spot et train principal sur la tramline, nez éventuellement dans le vent ; les appels « Check »
  déplacent l'avion par pas de 10 ft.
- **Manuel T&R AV-8B (NAVMC 3500.51B Ch 1, 2014, `.ignore/NAVMAC 3500.51B W CH 1.pdf`).** Aucune
  tolérance chiffrée non plus : chaque vol FCLP d'école (un Case 1, 4 VL, 3 STO) exige une moyenne
  de passe de 2,5 (échelle non rappelée, sans doute celle du §16.7), 30 posés verticaux au moins
  sont exigés pour FCLP(D), et tout le reste renvoie
  au manuel 00-80T-111, au NATOPS LHA/LHD (00-80T-106) et au guide de standardisation de VMAT-203,
  ces deux derniers n'ayant pas été lus.
- **MOOSE `Ops.Airboss` (AV-8B, mentions « Pene testing »).** Bandes élargies sur navire V/STOL :
  pente +0,7/+1,4/+1,9° et −0,5/−1,2/−1,5°, lineup 1,8/2,8/3,8/4,5° (CVN : 0,4/0,8/1,5°,
  −0,3/−0,6/−0,9° et 0,5/1/2/3°). Début de groove à 3/4 NM seulement ailes à plat (gîte ≤ 3,5°).
  Un gros écart toléré en IC ou à la rampe sans tomber à `--`. Aucune AoA dans la note ni dans le
  waveoff. Waveoff entre 1/4 NM et 75 m à +2,6/−2,2° de pente ou 4,1° de lineup. « Cleared to
  land » quand l'avion est dans une boîte de 60 m sur 30 m par le travers du spot avec moins de
  30 km/h d'écart de vitesse au navire ; « Stabilized » au-dessus du spot (boîte de 20 m) sous
  15 km/h ; posé sans cette autorisation = `C`. `_OK_` : aucun écart et groove de 60 à 65 s.
- **Ce que cela éclaire.** La pente à 3° coupe 350 ft à 0,72 NM et 300 ft à 0,57 NM : à 3/4 NM un
  avion en palier dans la plage du manuel est sous la droite par construction. La lecture « basse »
  de la porte 3/4 NM et sa lecture en virage relèvent donc du même défaut de mesure, pas du
  pilotage. La notation par épisodes, en production, ne lit plus les portes : ses bandes sont des
  constantes distinctes (`GROOVE_POLICY` et tailles des phases, `src/vstol_grading.rs`), égales
  aux valeurs CATOBAR pour le groove.

**Chantier approuvé le 28 décembre 2026 : Case III V/STOL (AV-8B/Tarawa). Axe, pente et phases par
l'arrière et diagnostic NATOPS codés, essayés sur la simulation ; cas, axe et pente aussi lus en
direct sur des avions de l'IA. Les vols humains restent à faire.** Le plan
de détection du cas l'avait laissé de côté (`docs/CASE_RECOVERY_DETECTION_PLAN_2026-09-26.md`, §7).
Le Case III CATOBAR se réutilise jusqu'à environ 1 NM du navire ; l'axe d'approche et la fin de
passe sont propres au V/STOL.

Doctrine (NAVAIR 00-80T-111, juillet 2004, §6.5 et §6.6) :

- Case III sous 1 000 ft/5 NM, ou de nuit **sans NVG** ; de nuit avec NVG, le Case 1 reste permis.
- 1 200 ft à 12 puis 5 DME, 1 000 ft à 3 DME, 700 ft à 2 DME, 400 ft à 1 DME ; pente à 3° ; appel
  « Ball » entre 1 et 2 NM, jamais sous 400 ft de nuit sans la ball ; hover stop entre 0,5 et
  0,8 DME ; spot 7.5 sur LHA.
- Nuit sans NVG : par l'arrière, sur la tramline, environ 50 ft au-dessus du pont à la rampe, puis en
  avant jusqu'au spot et descente verticale. Le manuel ne l'écrit pas mot pour mot : déduit du §6.6
  (« rather than over the stern »), de la tramline comme référence de lineup et du HPI, et confirmé
  par un pilote de Harrier (The War Zone, article 42664 : « we fly straight up the stern »).
- Nuit avec NVG : décalage à bâbord, pas avant l'appel « Ball ». Jour : décalage permis.

Le groove se note depuis l'axe et la pente de l'approche volée, tramline ou bâbord
(`project-derived-v11`, règles et résultats dans [AGENTS.md](AGENTS.md), « Notation V/STOL par
épisodes »). La mise en production de cette version reste à décider par l'utilisateur. Limite
constatée sur les passes simulées de `src/vstol_simulation.rs` (géométrie supposée) :

- **Décalé à bâbord, suivre l'OLS jusqu'à la rampe sort `C`.** Le §6.3 demande 120 ft par le travers
  du spot, plus haut que là où l'OLS mène : la règle est conservée, à confirmer en vol.

Essais avec l'IA des 28 et 29 décembre 2026 (détail dans AGENTS.md) : de nuit ou sous brouillard,
l'AV-8B de l'IA ne se pose pas, et de jour il se pose toujours par un circuit, loin devant le spot.
Aucune passe par l'arrière n'a donc été posée : le palier, le stationnaire au-dessus du spot et la
note qui en sort ne peuvent être exercés que par un pilote.

MOOSE `Ops.Airboss` a aussi deux références : en Case III, 120 ft au-dessus du spot, au lieu de par
le travers.

Étape restante :

5. Voler les deux approches avec un pilote humain, de préférence après les passes Case 1 de l'étape 2
   du chantier précédent, qui calibrent la descente et le contact. Y vérifier le choix de l'axe
   (`vstol_assessment.approach_axis`) : fenêtre de 463 à 50 m, décalage après l'appel « Ball », cross
   anticipé, et choix par la pente loin des deux axes (`nearest_slope_neither_axis_held`). Par l'arrière, y vérifier aussi la pente (`vstol_assessment.groove.slope`, et la ball
   vue par le pilote quand LSO le lit sur la pente), le palier et le stationnaire au-dessus du spot
   (`level_over_deck`, `hover_over_spot`), et relire Discord et le PNG.

À trancher ou à vérifier :

- **la bande de pente sans écart, de 3,0 à 3,5°**, prise par défaut parce que les sources divergent
  (manuels à 3°, fichier DCS du Tarawa à 3,5°) : à garder, ou à resserrer sur l'une des deux
  (`VstolReference::over_the_stern_slope`, `src/vstol_grading.rs`) ;
- **les tolérances du palier et du stationnaire au-dessus du spot**, reprises par défaut du
  stationnaire par le travers et de la translation (`PROJECT-DERIVED`, aucune source chiffrée) ;
- si DCS calcule la ball du Tarawa depuis l'œil du pilote, et l'assiette en approche : à 8° à cabrer,
  l'œil est environ 0,5 m plus haut que LSO ne le lit ;
- le guidage disponible : d'après un fil du forum DCS (topic 186263, DCS 2.5.2), l'AV-8B ne reçoit
  pas l'ICLS du Tarawa et arrive au TACAN ; aucun correctif trouvé, à vérifier sur la version
  actuelle.

## Détection du cas de recovery (Case I / II / III)

Plan approuvé le 27 septembre 2026 : `docs/CASE_RECOVERY_DETECTION_PLAN_2026-09-26.md`.

- **Phase 1 : test de fumée live réussi le 27 septembre 2026** (serveur dédié, Caucasus, nuages
  manuels 5/10 à 3 000 m) : `status: available`, aucune `issue`, heure/date cohérentes. Constat :
  `enable_fog = false` et pas de `fog2`, mais `world.weather.getFogVisibilityDistance()` = 2 000 m et
  brouillard visible en jeu ; les drapeaux mission ne disent donc pas si le brouillard est présent,
  seules les valeurs runtime font foi. Relevé sans brouillard fait le 25 octobre 2026 (C7-a) : les
  deux valeurs runtime valent 0, l'hypothèse « nul = absent » tient sur un échantillon. Restent à
  enregistrer : une mission `fog2`, un preset ED et un preset ATMOS-X ; et l'appel Marshal de la
  première mission du 27 septembre (attendu Case III, brouillard < 5 NM).
- **Phases 2, 3 et 5 implémentées, non validées live** : classificateur ED + diagnostic NATOPS,
  table de presets, requêtes en tâche de fond, JSON `recovery_case`, migration SQLite 9, champ
  Discord et libellé PNG, `flown_approach` et diagnostic de discordance. Aucune note ne change.
- **Phase 4, campagne de calibration (à faire par l'opérateur)**, liste complète des tests C1 à C9
  avec exemples dans `docs/CASE_RECOVERY_CALIBRATION_2026-09-27.md` : missions dédiées, relevé
  `run-live-buffered.ps1 -Weather -Carrier <unité>` avant chaque check-in, appel Marshal noté (idéalement via
  la journalisation temporaire de `message.parameters.case`, `clouds_density`, `clouds_ceiling` et
  `visibility` dans `Scripts/Speech/common.lua`, sur un PC de calibration uniquement). Hypothèses à
  confirmer ou remplacer (champ `assumptions`) : seuil de « dark » (−6°), densité d'un preset
  depuis sa description METAR, plafond d'un preset (base mission + décalage de la couche basse),
  brouillard absent quand la valeur runtime est nulle, décalages UTC des théâtres (table MOOSE).
- **Revue humaine des `straight_in` du corpus** (`groove-ab`) : 20 septembre 09:25 (attendu),
  6 septembre 03:20 (`--` enregistré → OK avec la phase 6 ; une partie de l'écart peut venir des
  évolutions du grading depuis), 8 septembre 19:12 (garde son entrée Case I à 1 397 m) et
  12 septembre 17:54. Confirmer sur leurs PNG de pattern qu'il s'agit de vraies finales longues.
- **Phase 6, première validation live acquise (C9-a), le reste ouvert.** Le straight-in Case III de
  nuit du 25 octobre 2026 (un pilote, F-14B(U), détail dans AGENTS.md) a produit l'entrée
  `case_iii_straight_in_three_quarter_nm`, `case_iii_straight_in = true`, `flown_approach =
  straight_in`, `mismatch = false` et une note `(OK)` publiée sur JSON, SQLite, PNG et Discord.
  L'appel Marshal (Case III, nuit, ciel clair) a été entendu mais pas journalisé ; ce point ne
  calibre donc pas le seuil « dark » (soleil à −13,7°, nettement sous −6°). Restent : C9-b
  (straight-in de jour, discordance D4 avec sa note et son diagnostic), C9-c (pattern overhead en
  conditions Case III), C9-e (virage de correction > 10° dans la finale), C9-f (finale décalée de
  3°), C9-g (`_OK_` sans temps de groove), plusieurs pilotes et types, et la comparaison à
  l'appréciation d'un LSO humain. Six Case III de l'IA (28-29 décembre 2026, cinq F/A-18C et un
  F-14B, de nuit ou sous brouillard) confirment l'entrée et le cas, sans rien dire de la note : aucun
  pilote ni LSO humain. C9-c n'a pas été obtenu avec l'IA au porte-avions ; la discordance n'a été
  lue en direct qu'au Tarawa, sur un AV-8B de l'IA.

## Décisions produit encore ouvertes

- **`NC` ou statut neutre dédié.** Choisir le libellé pilote et l’impact sur le greenie board pour
  un cas neutre par construction. `grading_availability`, `assessment_scope` et `cause(s)` apportent
  déjà la distinction machine ; ne pas changer `pass_grade` sans décision produit.
- **AoA cockpit par draw argument.** Ne rouvrir cette piste qu’avec un balayage empirique DCS ou une
  preuve ModelViewer pour les types concernés ; l’argument est absent du T-45 et aucune source
  primaire n’a été trouvée pour les autres.
- **Puissance moteur.** Maintenir hors périmètre tant que DCS n’expose pas les données nécessaires.
- **Auteur du waveoff.** Seul le LQM DCS le nomme (`WO`/`OWO`) ; ne jamais le déduire de la seule
  trajectoire.
- **Point du `WO` et finale non couverte — à arbitrer.** Un `WO` dont la trajectoire n'atteint pas
  463 m perd son point (`insufficient_coverage`, `Track::finish()`), donc un avion renvoyé avant
  1/4 NM n’est pas traité comme un avion renvoyé après. Décider si c’est voulu.
- **Modèle statistique de notation.** Écarté faute de corpus aligné de notes LSO humaines et traces
  DCS ; ne reprendre qu’avec une nouvelle source de vérité exploitable.

## Préparation release et exploitation

- ~~Remplacer la dépendance locale `../DCS-gRPC/stubs` par un pin Git immuable~~ — fait : pin sur le
  tag `v0.9.2` du fork `sevenfifty777/rust-server`. Reste à valider live la ligne serveur réellement
  déployée selon le runbook d’AGENTS.md.
- Exécuter `cargo audit` localement dès que l’outil est disponible ; la CI le fait déjà.
- Chronométrer en staging la bascule et le rollback avec le vrai wrapper de service, les vraies
  permissions et une copie de la base. L’objectif de cinq minutes n’est pas encore prouvé.
- Vérifier `--positions-only` en usage prolongé et multi-recovery, notamment son p99 <300 ms.
- Pendant une preuve live, lancer LSO et le monitoring dans des processus séparés afin que l’arrêt
  du monitoring ne tue pas une recovery en cours.

## Matrice de validation avant promotion majeure

Chaque preuve doit conserver versions/hash, mission, horodatage UTC, logs bruts et vérité attendue
écrite avant analyse, selon le protocole d’AGENTS.md.

1. CATOBAR nominal, câbles DCS 1–4 et vérité indépendante.
2. Pattern puis finale ; waveoff, bolter et nouveau circuit sans contamination inter-track.
3. Événements absents, dupliqués, tardifs et réordonnés ; fermeture/reconnexion du stream.
4. Hook complet sur F/A-18C, T-45, F-14A/B/B(U), y compris timeout/error/stale et passe >128 s.
5. AV-8B/Tarawa : VL, RVL, rebond, double contact, T&G et go-around ; Case III par l'arrière et
   décalé à bâbord.
6. Navire en ligne droite, virage et accélération autour des seuils de skew.
7. Respawn, rotation de mission, changement de slot, homonymes et changement d’epoch.
8. Hornet/CVN et AV-8B/Tarawa simultanés ; deux recoveries complètes simultanées sur un navire.
9. 40 joueurs/deux navires, puis stress trois porte-avions.
10. Hook indépendant contre `--legacy-inline-hook-sampling`, avec `--no-acmi` et RPC hook retardé.
11. Source unary contre buffered ; livraison à 300 ms/1 s, gel producteur, capacité/rétention,
    retry du même `after_sequence` et continuité des snapshots intermédiaires.
12. Détecteurs actifs puis suspendus pendant le groove.

Pour chaque événement, corréler charge utile et ordre d’arrivée entre DCS, DCS-gRPC et LSO. L’ACMI
LSO peut compléter le diagnostic, jamais servir de source indépendante pour les événements live.
