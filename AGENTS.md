# AGENTS.md — Contexte machine-first pour DCS-gRPC-lso

> Document de continuité, à tenir à jour à chaque changement significatif de code ou de contrat.
> Dépôt `E:\DCS stuffs\Initiative ESG\DCS-gRPC-lso`, branche de travail `dev`. `git log -1` et
> `git status` font foi pour le dernier commit et l'état du working tree : ils ne sont pas recopiés
> ici. Crate `lso` 0.5.0, Rust 2021 ; les changements postérieurs à 0.5.0 sont sous `Unreleased`
> dans [CHANGES.md](CHANGES.md). Grading `project-derived-v13`, rapports JSON `schema_version` 9,
> stubs DCS-gRPC `v0.10.0`. Le greenie board est la page LSO du DCS Web Dashboard, qui lit `lso.db`
> directement (WAL) : LSO n'embarque aucun dashboard.

Pour un résumé humain, vulgarisé, du fonctionnement du module : voir [primer.md](primer.md).
Pour la roadmap, les décisions ouvertes et les bugs connus non résolus : voir
[tasking-roadmap.md](tasking-roadmap.md). Pour l'historique synthétique de toutes les versions : voir
[CHANGES.md](CHANGES.md).

## Règles de maintenance des documents markdown racine

Ce dépôt maintient quatre documents markdown à la racine selon des règles strictes, à appliquer
automatiquement par le modèle à la fin de toute session de travail ayant modifié le code, le
contrat de données ou la conception du projet de façon significative — sans attendre une demande
explicite de l'utilisateur :

- **[AGENTS.md](AGENTS.md)** (ce fichier) : machine-first, technique, exhaustif sur l'état courant.
  Reconstruit/édité pour ne refléter que l'état factuel actuel du code et des contrats — jamais de
  trace d'anciennes versions, de formulation "auparavant X, maintenant Y" une fois la transition
  terminée, ni de journal de session. En cas de changement significatif : mettre à jour ce fichier
  en fin de session, supprimer toute information devenue obsolète plutôt que l'annoter comme
  périmée.
- **[tasking-roadmap.md](tasking-roadmap.md)** : roadmap technique et humaine — idées, choix
  ouverts, arbitrages à faire, bugs confirmés mais non corrigés, corrections faites mais non encore
  revalidées en mission live. Dès qu'un chantier qui y était listé est terminé **et** revalidé (ou
  dès qu'un point est explicitement tranché sans besoin de revalidation), son entrée est supprimée
  d'ici ; le fait qu'il a été fait, et l'essentiel technique du "pourquoi", migre dans
  [CHANGES.md](CHANGES.md) (et dans AGENTS.md si ça touche l'état durable du système). Ne doit
  contenir, à tout instant, que des points **encore en suspens** — jamais un historique de ce qui a
  déjà été résolu.
- **[primer.md](primer.md)** : human-first, vulgarisé pour un public non-développeur, présente le
  projet dans son ensemble et la logique de notation en détail mais sans jargon de programmation.
  Mis à jour après tout changement de comportement observable par un pilote/LSO humain (nouvelle
  règle de notation, nouveau champ de rapport visible, correctif changeant un verdict). Purgé des
  informations obsolètes à chaque mise à jour : un bug corrigé n'y reste documenté que si comprendre
  qu'il a existé aide à comprendre la règle actuelle (sinon, le retirer) ; jamais deux versions
  contradictoires d'une même règle.
- **[CHANGES.md](CHANGES.md)** : technique, historique, format changelog (Added/Changed/Fixed/
  Security, section `Unreleased` depuis le tag `0.2.0`). Mis à jour à chaque fois que les documents
  ci-dessus perdent une information devenue obsolète suite à un changement significatif : la version
  synthétique de ce qui a été fait (quoi, pourquoi en une ligne, quel fichier de code) y est ajoutée
  au même moment, jamais reconstruite plus tard de mémoire. Ne pas y remettre le détail narratif de
  session (dates de test, discussions de conception) qui appartient à l'historique Git lui-même — un
  `git log`/`git show` sur le commit correspondant fait foi pour ce niveau de détail.

Ordre d'application typique en fin de session : coder + tester -> mettre à jour AGENTS.md avec le
nouvel état factuel -> ajouter l'entrée correspondante dans CHANGES.md -> retirer de
tasking-roadmap.md ce qui est résolu (ou ajouter ce qui reste ouvert) -> mettre à jour
primer.md si le comportement observable par un utilisateur a changé.

Le déploiement/rollback, la spécification de notation détaillée et les contrats de données sont
documentés dans ce fichier plus bas. La vulgarisation sans jargon de la logique de notation vit dans
[primer.md](primer.md). Les documents de `docs/` sont des références ou des revues datées (voir
"Fichiers de contexte associés") ; en cas d'écart, le code puis ce fichier font foi.

## Règles de vérité

Ordre des sources : résultat fraîchement exécuté sur le worktree > code courant > artefact live
identifié > décision/contrat > cible de refonte > documentation historique/hypothèse. Ne jamais
conclure depuis une checklist ou un ancien résultat.

Préserver les modifications utilisateur. Ne jamais annoncer de validation DCS live, de
compatibilité fonctionnelle DCS-gRPC hors de la ligne mineure déjà validée à l'exécution, ou d'une
amélioration du p99 sans preuve nouvelle. Ne pas modifier le fork DCS-gRPC/Lua sans demande
explicite. Ne pas relever le seuil de 300 ms, interpoler une coupure proche de 900 ms, fabriquer
une trajectoire, traiter l'ACMI LSO comme source indépendante, exposer un UCID hors SQLite/API
privée, ou déplacer silencieusement le métier dans Lua.

## État exécutable vérifié

Branche `dev`, 29 décembre 2026 :

- `cargo test --locked --no-fail-fast` : **581 réussis, 0 échec, 1 ignoré** (578 tests du
  binaire + 3 tests de provenance) ;
- `generate_chart_images` (`src/tests.rs`, cinq ACMI CATOBAR de `tests/recordings`) et
  `generate_vstol_chart_images` (`src/vstol_simulation.rs`, passe V/STOL de référence) écrivent
  leurs PNG d'approche et de pattern dans `target/test-charts/` ; relus visuellement après le
  passage au style du site ;
- `cargo fmt --check` et `cargo clippy --locked --all-targets -- -D warnings` propres ;
- `lso.exe --config <essai> grade-ab .ignore` avec `benefit_of_doubt_at_touchdown = false` : sur
  les 110 passes locales notées `OK`/`(OK)`/`--`, 23 passent de `(OK)` à `--` et aucune autre note
  ne change ; avec une configuration égale aux valeurs compilées, aucune colonne n'est ajoutée ;
- même commande avec `cap_at_ok_parentheses = true` : sur les 84 passes humaines de ces 110, 12
  passent de `--` à `(OK)`, et 10 sur les 26 passes IA ; aucune autre note ne change ;
- les tests du grading v7 couvrent les quatre zones et leurs délais post-pic, corrections
  bonne/moyenne/mauvaise, aggravation initiale puis correction rapide récompensée,
  stagnation/aggravation/oscillation, bruit isolé, axes multiples
  sans cumul, AoA F/A-18C/F-14/T-45, AoA non fiable sans pénalité et priorité du Cut ;
- les tests P0 couvrent gate ponctuelle absente mais bracketée par la trajectoire continue à
  `<=300 ms`, refus au-delà, finale `ApproachOnly` notée sans points (CATOBAR et V/STOL), rejeu
  filtré du journal événementiel, LQM tardif et reconnexion explicitement comptée ;
- les tests de couverture de la finale CATOBAR couvrent trajectoire complète, arrêt avant 463 m,
  intervalle de 400 ms (refusé) et de 290 ms (accepté), temps répété, repli sur les portes sans
  trajectoire, porte 1/2 NM refusée avant une entrée en groove à 900 m (passe notée `OK`), mesure
  invalide isolée dans le bracket d'une porte (tolérée en CATOBAR comme en V/STOL) et V/STOL
  inchangé ; `grade-ab .ignore` (218 passes notées) et les 19 rejeux ACMI de
  `tests/recordings` donnent les mêmes notes qu'avant ce changement ;
- les tests déterministes du détecteur Case I couvrent sortie nominale, undershoot, overshoot,
  lineup/route/corrections imparfaits, durée de roll-out insuffisante ou suffisante, outbound, gap
  `>300 ms`, retour du temps source, faux initial/break/vent arrière/straight-in, waveoff puis
  nouvelle branche, V/STOL inchangé et parité du détecteur pur avec `groove-ab` ;
- la géométrie lineup près du pont couvre une sévérité latérale constante dans les 150 derniers
  mètres, l'exposition de l'écart brut et le maintien de la sanction d'un vrai écart de 5 m ;
- la segmentation pure du pattern couvre un circuit simple, deux survols suivis de la finale et une
  discontinuité temporelle ; la revue visuelle d’un PNG nominal est propre ; le corpus multi-circuits
  de septembre 2026 ne peut pas être rerendu depuis ses JSON, qui ne sérialisent pas `pattern_datums` ;
- un test dédié couvre le repli de la référence AoA sur la probe haute quand la probe basse reste la
  sentinelle vent `180°/0,0 m/s` après retry ;
- la simulation V/STOL ([src/vstol_simulation.rs](src/vstol_simulation.rs), tests uniquement) fait
  voler dans `Track` une passe Case 1 AV-8B/Tarawa complète, du vent arrière au posé vertical, sur
  un navire en route : passe de référence (roll-out à 0,75 NM, groove à 350 ft) posée sur le spot,
  trois portes valides, `_OK_` et 5,0 points (l'ancienne note des portes, `vstol_gate_grade`, y
  lisait `OK` et 5,0 avec le bonus) ; même lecture quels que soient le cap et la vitesse du
  navire ; second `Land` refusé ; lettre de spot A/B/C/D lue de bout en bout. Elle montre
  aussi les phases de `vstol_phases` avec les valeurs volées, des variantes (stationnaire 30 ft
  trop haut ou errant, dérive pendant la translation, posé dur, nez décalé) lues comme telles sans
  que l'ancienne note des portes bouge, la même lecture quels que soient le cap et la vitesse du navire, et un
  événement de toucher livré avant les derniers échantillons ou 0,6 s après le contact. Sans
  aucun événement de toucher, la même passe est lue posée depuis le pont (toucher de repli) avec
  la même note, les mêmes points et le même spot, et l'enregistrement s'arrête 10 s après ce
  contact ; un événement 1,5 s après le contact reste la source du toucher. Un stationnaire qui
  glisse à 180 m en avant du spot puis se pose est noté `Recovered` et `--`, avec ou sans
  événement, et n'est plus fermé en `WO?` (le test échoue sans la règle de maintien près du pont). Un posé qui
  traverse le pont de 48 m pendant 8 s avant d'y être remis est daté à l'arrivée sur le pont, avec
  la note, les points et le spot de la passe de référence, sans événement comme avec un événement
  reçu pendant la chute. C'est une simulation géométrique : elle ne prouve rien du comportement de
  DCS ;
- la notation V/STOL par épisodes (note de production depuis `project-derived-v8`,
  `vstol_assessment`) lit sur cette simulation : passe de référence `_OK_` et 5,0 points, quels
  que soient le cap et la vitesse du navire, sans événement de toucher, avec traversée du pont ou
  après un appel waveoff DCS ; groove en palier à 300 ft `_OK_` (ancienne note des portes 4,67) ;
  roll-out à 0,6, 0,5 et 0,4 NM noté depuis la sortie de virage, `_OK_` (ancienne note 4,33,
  4,33 et `NC`) ; ballon de 30 ft `--` (pente en `IN CLOSE`, stationnaire et translation trop
  hauts) ; stationnaire 30 m en avant `--` ; dérive de 12 m corrigée pendant la translation `OK` ;
  posé à 2/4/8 m du spot `OK`/`(OK)`/`--` (ancienne note `OK`, 4,75/4,5/4,0) ; descente finale de
  3 s (4,9 m/s au contact) `--`, de 2,5 s (5,9 m/s) `C` ; stationnaire 180 m en avant puis posé
  `--`. L'ancienne note des portes lit
  `OK` dans tous ces cas. Sur les 41 rapports IA de `.ignore/vstol-ia` (`grade-ab`, rapports
  écrits en v7), toutes les finales sont reconnues par leur roll-out vers 1,1 NM ; 20 posés
  restent `--` (posés 112 à 156 m du spot), 13 `WO?` et trois finales sans issue `--` sans points
  restent inchangés, et cinq posés de la capture `20261221-150734` passent de `--` à `C`, artefact
  de ces anciens rapports dont la lecture de contact date de la traversée du pont (13 m/s ; 1,5 à
  1,8 m/s dans les captures suivantes) ;
- la même simulation vole des passes Case III (`CaseThreePass`), géométrie supposée : tout droit
  depuis au plus 3 NM. Décalé à bâbord, pente à 3° vers 120 ft par le travers du spot, dès le début
  ou depuis la tramline entre 1,5 et 1 NM ou entre 1 et 0,6 NM : `_OK_`, axe `port_offset`. Par
  l'arrière, l'œil à 50 ft au-dessus du pont à la rampe puis en palier jusqu'au spot, sur 3,5° ou 3°
  et depuis un circuit Case 1 : `_OK_`, axe `tramline`, groove fini à la rampe, `level_over_deck`,
  `hover_over_spot` et `vertical_descent` notés, quels que soient le cap et la vitesse du navire.
  Pente volée de 2,8° ou 3,7° `_OK_`, de 2,6° ou 3,95° `OK`. Hauteur à la rampe : 0,8 m trop bas ou
  0,6 m trop haut `OK`, 3 m trop bas `(OK)`, 5 m trop haut `--`, 5 m trop bas `C` ; viser 120 ft
  au-dessus du spot fait passer 5 m trop haut, `--`. Au-dessus du pont : 4 m trop haut ou trop bas
  gardés `(OK)`, 7 m trop haut `--` ; 4 m à côté de la tramline `_OK_`, 7 m corrigés `OK`, 16 m
  corrigés `(OK)` ; arrêt 7 m avant le spot puis rapprochement `OK`, 18 m avant `--`. Un posé roulé
  par l'arrière n'a aucune phase au-dessus du pont et reste noté. Écart latéral réel sous
  1/4 NM, à gauche comme à droite, même note sur les deux axes : 6 m corrigés `OK`, 12 m corrigés
  ou 6 m gardés `(OK)`, 12 m gardés `--`. Tenu entre les deux axes : `(OK)` à 5 et 7 m de l'axe
  bâbord ou à 3,7 et 6,7 m de la tramline, `--` de 8 à 12,8 m de l'axe bâbord, où la pente volée
  choisit l'axe. Décalage tardif, dans
  un sens comme dans l'autre : `OK` entre 0,6 et 0,4 NM, 0,4 et 0,2 NM ou 0,3 et 0,1 NM, `(OK)`
  entre 0,25 et 0,05 NM, `--` entre 0,2 et 0,03 NM. **Limite connue, testée comme telle :**
  à moins de 7,9 m de l'axe bâbord, suivre l'OLS jusqu'à la rampe au lieu de viser 120 ft par le
  travers sort `C` ;
- `grade-ab .ignore` avec la pente et les phases par l'arrière, comparé au binaire du commit
  `92f8d25` : tableau CATOBAR identique, et les 45 rapports V/STOL, tous de l'IA et tous lus sur
  l'axe bâbord (2,5 à 2,6° au pire de cet axe, au moins 10,3° de la tramline), gardent note, points,
  cause, groove et raison. Tous les PNG CATOBAR et V/STOL de `target/test-charts/` sont identiques
  au bit près, sauf ceux de l'arrivée par l'arrière ;
- finale V/STOL trop haute, sur la même simulation : tenue à 550 ft jusqu'au travers du spot ou à
  la rampe (Case 1, Case III sur les deux axes) puis descente au stationnaire, `--` et 2,0 points,
  raison « finale volée entièrement au-dessus de 500 ft » ; tenue à 400 ft, `--` et 2,0 points,
  posé mesuré alors que l'entrée en groove live (300 ft) n'a pas eu lieu. `grade-ab .ignore` et
  `groove-ab .ignore` donnent les mêmes notes que le binaire du commit `56cb250`, et les PNG de
  `target/test-charts/` sont identiques, sauf celui qui porte maintenant un libellé de cas. Copies
  des 24 `lso.db` locaux (107 passes) migrées sans perte. Rien de cela n'a été exercé en direct ;
- cas limites V/STOL, sur la même simulation : groove de 1,3 NM remonté 60 ft au-dessus de la pente
  vers 500 ft `OK` avec ses points, et 4 m de part et d'autre de l'axe dans les 25 derniers mètres
  `OK`, sans trou de capture lu ; dernier virage fini à 700 ft, `--` et 2,0 points, corrigé à 1/4 NM
  ou jamais ; finale tenue à 400 ft et posé après un appel waveoff DCS, tous deux sans événement de
  toucher, lus posés ; roll-out à 1 NM reconnu à 10 Hz, `_OK_` ; stationnaire de 15 m d'aller-retour
  en 8 s reconnu et noté, `OK` ; arrêt 30, 45 ou 90 m en avant du spot, après glissade ou sans s'être
  arrêté par le travers, `--` ; par l'arrière, arrêt 40 m avant le spot `--`, et stationnaire
  oscillant de 12 m reconnu et noté. Sur `.ignore`, `grade-ab` et `groove-ab` donnent les mêmes notes,
  points, causes et raisons que le binaire du commit `9d42d83` ; `grade-ab` relit les phases écrites
  dans les rapports, il n'exerce donc pas leur détection. Rejouée sur les séries enregistrées de l'IA,
  celle-ci nomme leurs stationnaires et leur translation, environ 140 m en avant du spot. PNG de `target/test-charts/`
  identiques à la référence, sauf un libellé de cas propre à ce même commit. Rien de cela n'a été
  exercé en direct ;
- réglages `[grading.vstol]` : chaque clé atteint sa propre tolérance sans toucher aux réglages
  CATOBAR, les valeurs hors plage ou en désordre sont refusées, et une passe simulée change de note
  avec eux. `lso.exe --config <essai> grade-ab .ignore` ajoute la colonne de configuration au tableau
  V/STOL. La page de réglages, dans Chrome sans interface, passe 23 contrôles (lecture, saisie,
  bornes, écriture du fichier) ;
- diagnostic du cas V/STOL, comparé au binaire du commit `ebda71f` sur `.ignore` : `grade-ab`
  identique ; `groove-ab` identique, sauf la colonne `flown_approach` des 45 rapports V/STOL de
  l'IA, tous `overhead_pattern` (roll-out vers 1,1 NM). Sur les passes simulées, un circuit Case 1
  est `overhead_pattern`, une finale Case III `straight_in`, sur les deux axes ;
- captures IA du 21 décembre 2026 (`.ignore/vstol-ia/captures/`, même mission, serveur, DLL et
  Lua DCS-gRPC) : `20261221-125514`, binaire d'avant le toucher de repli, deux événements de
  toucher sur huit posés ; `20261221-150734`, binaire du commit `c30179c`, aucun événement sur
  huit posés, les cinq posés du navire A lus en direct par le toucher de repli (`Recovered`, `--`,
  2,0 points, 144 à 148 m en avant du spot 7.5, enregistrement arrêté 10 s après), les quatre
  passes du navire B fermées en `WO?` ; `20261221-162649`, binaire du commit `1589ddf` (maintien
  près du pont limité à 300 m), trois événements de toucher sur huit posés, reçus avec l'avion
  coincé 8 à 13 m sous le pont : les cinq posés du navire A sont `Recovered` (`--`, 2,0 points,
  spot D à 120-153 m), tous datés à l'arrivée sur le pont (deux par le repli, 8 s avant la remise
  sur le pont ; trois par événement, 3 à 5 s avant lui, `before_contact` à 1,5-1,7 m/s) ; les
  quatre passes du navire B ne sont plus fermées à 150 m mais au passage des 300 m, l'IA dérivant
  jusqu'à environ 420 m du spot avant de revenir se poser ; `20261221-174035`, binaire du commit
  `d13532e` (600 m, sans le rapprochement), un événement sur huit posés : les cinq posés du navire
  A sont lus et datés à l'arrivée sur le pont (quatre par le repli, un par événement), les trois
  passes B qui se sont posées sont fermées en `WO?` au moment où l'IA revient d'un bond vers le
  pont (59 m/s relatifs en un échantillon, depuis environ 365 m à bâbord) ; `20261221-184019`,
  binaire du commit `f5483cf` (rapprochement compris), deux événements sur huit posés : les huit
  posés, cinq sur le navire A et trois sur le navire B, sont `Recovered` (`--`, 2,0 points, spot D
  à 119-156 m) et datés à l'arrivée sur le pont (six par le repli, 7,6 à 8,2 s avant la remise
  sur le pont ; deux par événement, 2,8 et 5,3 s avant lui) ; B4 est resté en attente à 914 m sans
  approcher, B5 était encore en stationnaire à 33 m au-dessus du pont, suivi, à la fin de la
  mission, sans rapport. `grade-ab .ignore` reste identique (il relit les JSON). Comportement de l'IA DCS : aucun pilote humain n'a exercé ces règles ;
- capture IA du 28 décembre 2026 (`.ignore/vstol-ia/captures/20261228-204744`, même mission,
  serveur, DLL et Lua, binaire propre du commit `95896bd`), première exécution en direct de
  `project-derived-v8`, arrêtée après quatre posés (navire A trois fois, navire B une fois) :
  trois touchers lus par le repli, un par événement DCS. Les quatre passes sont `Recovered`, `--`,
  2,0 points, spot D à 141-151 m, raison « posé loin du spot » ; groove reconnu par son roll-out
  vers 1,1-1,2 NM et couvert ; seule la descente verticale est notée, stationnaire et translation
  restant absents loin du spot 7.5. Note, points, éligibilité et cause concordent entre le JSON et
  SQLite, note et points avec le PNG relu de la première passe. Discord n'a pas été exercé (aucun
  webhook) ;
- essais Case III avec l'IA de DCS, nuit du 28 au 29 décembre 2026 (`.ignore/case3-ia/` : missions,
  scripts, attendus écrits avant le premier lancement, `captures/`), serveur local 2.9.34.31370,
  CVN-73 et Tarawa, binaires issus d'un working tree dirty sur `ebda71f` ; aucun pilote humain.
  Résultats :
  - cas lu en direct comme attendu (`lso weather` et rapports) : nuit claire, `III` sur les deux
    navires, NATOPS `III` au CVN et `indeterminate` avec `night_readings` (`aided` `I`, `unaided`
    `III`) au Tarawa ; brouillard de 2,2 à 2,5 NM, de nuit comme de jour, NATOPS `III` sur les deux ;
  - CVN : de nuit ou sous brouillard, l'IA vole d'elle-même un Case III (attente à 6 000 ft et plus,
    palier à 1 200 ft, pente depuis 3 NM). Six appontages (cinq F/A-18C, un F-14B) : entrée
    `case_iii_straight_in_three_quarter_nm` à 1 386-1 388 m, trois portes, `straight_in`, `mismatch`
    faux, `OK` ou `(OK)`, brin DCS affiché. Brin LSO : 2 comme DCS pour le F-14B, aucun pour les
    cinq F/A-18C (voir [tasking-roadmap.md](tasking-roadmap.md)). Circuit Case I sous brouillard non
    obtenu : l'IA le quitte dès que le brouillard revient ;
  - Tarawa : de nuit ou sous brouillard, l'AV-8B de l'IA ne passe pas en logique de posé et descend
    dans l'eau. Un posé obtenu en ne remettant le brouillard qu'une fois l'avion dans son circuit :
    `overhead_pattern`, `mismatch` vrai, `approach_does_not_match_ordered_case`, `--` à 154 m du
    spot. Sept finales droites tracées par script, sans posé (`WO?`) : `straight_in`, axe `tramline`
    par l'arrière et `port_offset` décalé à bâbord (0,1° de l'axe volé, 7,8 à 7,9° de l'autre) ; à
    12 m de la tramline, `nearest_slope_neither_axis_held`, axe bâbord pour deux avions hauts, axe
    `tramline` pour un avion bas. **Aucune passe par l'arrière posée**, donc ni palier, ni
    stationnaire au-dessus du spot, ni note par l'arrière exercés en direct ;
  - JSON et SQLite concordent sur tous les rapports ; PNG relus. Capture à 50 ms, aucune perte ; la
    livraison ralentit avec le nombre de passes enregistrées ensemble (p95 de 90-100 ms pour une,
    190-300 ms pour deux, 1 070 ms pour trois) ;
- position brute du porte-avions (`datums[].raw_carrier_position`, 218 rapports locaux) : elle
  avance sans palier entre deux échantillons. La position lissée (`filtered_carrier_position`)
  retarde de 1,5 à 3,6 m en source bufferisée et de 5 à 20 m en unary (médianes par rapport).

Le corpus humain `.ignore/tests-20260908-1-humans`, capturé avec le binaire propre au commit
`42ebdecd499526ef9cbc42d7e7d139d37c388bd4` et les traces `-vv`, contient 28 rapports F-14B(U) de
deux pilotes : 17 T&G, un bolter, un `GRADE:WO` et neuf traps ou signatures d'arrêt. Les 28 captures
sont continues à 20 Hz (gap maximum 50 ms), sans observation source invalide ni perte de séquence
lecteur malgré 81 196 évictions internes du ring. La livraison reste tardive (p95 650-880 ms,
maximum 1 030 ms), mais 23 rapports restent `available/full`; les cinq `partial` ont exclusivement
`unconfirmed_arrest`. Le corpus valide la séparation live `GRADE:WO -> trois T&G -> WIRE# 2`, sans
contamination de LQM entre tracks. Les 28 PNG de pattern comptent 8 cas à deux branches, 18 à trois
et 2 à cinq ; la revue visuelle des deux cas à cinq branches, du WO et de traps confirme la
séparation et l'atténuation des circuits antérieurs pour CATOBAR/F-14B(U). Deux WO consécutifs,
V/STOL, pattern compacté à sa limite, overhead et waveoff sans LQM restent à couvrir. Plusieurs
paires de tracks des deux pilotes se chevauchent jusqu'à publication, dont deux T&G simultanés et
un bolter concurrent d'un T&G, sans collision d'artefact ni contamination inter-track observée.
Ce corpus calibre la référence lineup fixe de 150 m : avec un dénominateur réduit à 75 m, 320
échantillons de 12 rapports franchiraient `LATE_WINDOW_LU_DEG = 1,5°` pour un même écart latéral de
3,93 m. La comparaison à une vérité LSO en mission reste ouverte.

Le rejeu hors ligne `groove-ab` du détecteur Case I courant sur les 12 + 4 + 28 JSON humains des
7 et 8 septembre retrouve une entrée sur les 44 rapports ; 20 de ces roll-outs restent à bâbord du
corridor `-0,75°`, ce qui confirme que ce diagnostic n'est pas traité comme une obligation. Les
`datums` JSON sont sous-échantillonnés avant la zone notée et ne permettent de reconstruire ni
RPC/événement/UTC/vitesse absente ; ce résultat ne constitue aucune validation mission live du
comportement courant.

Les sessions humaines du 7 septembre ont été capturées avec des binaires issus d'un working tree
dirty (commits `b6308bc` et `8e1228a`) : elles servent de corpus de calibration, pas de validation
live. Deux waveoffs consécutifs restent à exercer. Voir [tasking-roadmap.md](tasking-roadmap.md)
pour les autres limites.

## Produit et périmètre métier

DCS-gRPC-lso est un client Rust/Tokio externe à DCS World (`lso.exe`). Il détecte les recoveries,
collecte les transforms avion/navire, construit une trajectoire relative, capture trois gates,
corrèle les événements, estime le câble, calcule un score de projet et produit les artefacts de
débrief (JSON, PNG, ACMI, SQLite, Discord).

- CATOBAR : F/A-18C, F-14A, F-14B, F-14B(U), VNAO T-45 sur Nimitz/Forrestal.
- V/STOL expérimental : AV-8B NA sur LHA Tarawa uniquement (voir [VSTOL.md](VSTOL.md)).
- Humains ; IA seulement avec `--ki`.
- Multi-avions/navires/recoveries isolé par session et génération.
- `lso run` live ; `lso file` rejoue seulement un ACMI créé par LSO ; `lso cadence-ab` et
  `lso groove-ab` sont des diagnostics hors-ligne en lecture seule, jamais des rejeux live ;
  `lso weather` est un diagnostic live en lecture seule qui imprime la météo mission brute.

Le grade est un score **PROJECT-DERIVED** `project-derived-v13` (CATOBAR inchangé depuis v7,
V/STOL noté par épisodes, sur l'axe, la pente et les phases de l'approche volée), jamais une certification
USN/USMC. Puissance moteur et mouvement du pont ne sont pas notés ; l'auteur d'un
waveoff ne vient que du LQM DCS. L'AoA
entre dans le classificateur CASE I CATOBAR uniquement quand la référence de vent est établie ; le
vent reste contextuel. Sink rate (`sink_rate_mps`)
et gîte (`bank_deg`), calculés depuis la télémétrie continue, restent contexte uniquement sur leur
amplitude/tendance générale, mais alimentent chacun un Cut dédié en cas d'excès soutenu près du pont
(voir "Gates, outcomes et câble" plus bas, qui fait foi pour la spécification exacte). Ne pas
modifier les règles CATOBAR/V/STOL sans demande dédiée.

## DCS-gRPC et dépendances

- Stubs : **pin Git immuable** sur le tag `v0.10.0` du fork `sevenfifty777/rust-server` (`Cargo.toml`
  `[dependencies.stubs] git = "https://github.com/sevenfifty777/rust-server.git"`, `tag = "v0.10.0"`,
  commit `a0dea7f`). Aucun checkout frère n'est requis : Cargo récupère le tag directement. Le fork
  contient `RecoveryService` (start/read/stop telemetry), et LSO en dépend directement pour la
  source bufferisée par défaut. La version compilée des stubs est relue depuis `Cargo.lock` par
  `build.rs` (`DCS_GRPC_STUBS_VERSION`, exposée par `crate::client::DCS_GRPC_STUBS_VERSION`) :
  c'est elle que comparent le contrôle de compatibilité et le champ `dcs_grpc_client_stubs` des
  rapports, jamais un littéral tapé à la main.
- `tonic = 0.13`. Contrainte durable : les clients
  générés par les stubs sont paramétrés par les types de transport de **leur propre** version de
  `tonic` (`tonic::transport::Channel` passé à `MissionServiceClient`/`UnitServiceClient`/
  `WorldServiceClient`, etc.) — la version `tonic` directe de LSO doit donc rester alignée
  major/minor avec celle déclarée par `dcs-grpc-stubs`, jamais choisie indépendamment.
- Le champ protobuf `dcs.common.v0.Unit.type` est optionnel (`Option<String>`) : une unité DCS sans
  type n'est jamais retenue comme candidate recovery (`check_candidate`, `src/commands/run.rs`,
  via `unit.r#type.as_deref().and_then(AirplaneInfo::by_type)` — `None` ne matche jamais), aussi
  bien à la découverte initiale qu'aux événements `Birth` ultérieurs. Nécessaire : sans type, LSO ne
  peut pas choisir en sécurité l'offset de crosse, les positions de brins, le glideslope ou les
  dimensions du porte-avions.
- URI par défaut `http://127.0.0.1:50051`, deadline/connect timeout 2 s, retry exponentiel sans
  limite totale, intervalle max 30 s.
- Compatibilité serveur : `dcs_grpc_compatibility` est calculé à l'exécution contre le serveur
  réellement connecté ; classification `compatible_same_api_line` avec avertissement pour une
  autre version mineure de la même ligne, `incompatible` pour une autre ligne. Aucune compatibilité
  fonctionnelle au-delà de cette classification n'a été validée live avec la version actuelle des
  stubs.
- Commit serveur épinglé : `a0dea7fb5f088a57b032243cacd7e76582933e46` (tag `v0.10.0`, release du
  13 septembre 2026). Aucun changement protobuf sur la ligne `0.9.x`/`0.10.x`. Le serveur déployé
  doit être exactement cette release (`maxActiveRecoveries` fait planter `StartRecoveryTelemetry`
  sur une release sans le helper `GRPC.errorResourceExhausted`), avec
  `recoveryTelemetry.enabled = true` (voir [docs/ADMIN_GUIDE.md](docs/ADMIN_GUIDE.md)).

**Procédure de repin du fork** :

1. Revoir l'historique du fork, le tag/release visé et le SHA de commit exact.
2. Comparer `Cargo.toml`, `stubs/Cargo.toml`, les changements protobuf, les dépendances de build et
   le changelog du dépôt serveur.
3. Ne changer que la valeur `tag`/`rev` de `[dependencies.stubs]`, sauf si le fork change aussi sa
   version `tonic` requise (voir contrainte ci-dessus) — auquel cas aligner la version `tonic`
   directe de LSO en même temps.
4. `cargo update -p dcs-grpc-stubs` pour régénérer le lockfile.
5. `cargo test --locked --no-fail-fast`, puis `cargo audit`.
6. Vérifier que `Cargo.lock` enregistre bien le SHA de commit complet visé.
7. Mettre à jour les références de version/commit dans [README.md](README.md) et ce document.
8. Test de fumée live contre un DCS World réel avant tout déploiement du nouveau binaire LSO —
   aucune promotion sur la seule base des tests unitaires/`cargo audit`.

## Architecture courante

```text
DCS / Mission Scripting Environment
  -> DCS-gRPC Lua + DLL (buffer circulaire RecoveryTelemetry)
  -> superviseur session/génération + inventaire initial/Birth + hub StreamEvents reconnectable
  -> registre de tâches par noms, IDs, session et génération
  -> détecteur par paire compatible
  -> record_recovery
       -> PositionCollector prioritaire
       -> EventCorrelator indépendant
       -> hook indépendant ou désactivé
       -> Track / gates / trajectoire continue / santé / grading
  -> ReportPipeline
       -> JSON create-if-absent
       -> ACMI / SQLite / PNG / Discord du producteur gagnant
```

Frontières implémentées (fichiers vérifiés présents) :

- [src/tasks/position_collector.rs](src/tasks/position_collector.rs) : deux transforms
  prioritaires, alignement et métriques ; aucune dépendance événements/hook/sorties.
- [src/tasks/event_correlator.rs](src/tasks/event_correlator.rs) : identité plane/carrier, LQM,
  touchdown, disparition et état du stream ; aucune modification de la complétude positionnelle.
- [src/tasks/event_hub.rs](src/tasks/event_hub.rs) : flux `StreamEvents` partagé par session,
  journal récent borné à 512 événements, abonnements filtrés par temps DCS et signalement des
  coupures/reconnexions.
- [src/tasks/report_pipeline.rs](src/tasks/report_pipeline.rs) : claim par `recovery_id`,
  publication atomique JSON/ACMI/PNG, rendu temporaire nettoyé et refus de remplacement.
- [src/tasks/record_recovery.rs](src/tasks/record_recovery.rs) : orchestration restante ;
  volumineux (>1700 lignes), mais les responsabilités critiques précédentes sont testables
  séparément. Le découplage complet vers `EventCorrelator`/`ReportPipeline` prévu par la refonte
  v3 n'est pas terminé — voir [tasking-roadmap.md](tasking-roadmap.md).
- [src/track.rs](src/track.rs) : géométrie, gates, crossings, hook evidence, complétude, santé,
  outcomes, trajectoire continue (`trajectory_deviations`) et grading.
- [src/commands/run.rs](src/commands/run.rs) : connexion, inventaire, respawns, registre de
  tâches, positions-only et supervision.
- [src/commands/cadence_ab.rs](src/commands/cadence_ab.rs) : commande `lso.exe cadence-ab`,
  diagnostic hors-ligne rejouant des `datums` déjà enregistrés avec un sous-échantillonnage
  artificiel, sans jamais modifier la capture live ni les fichiers d'entrée.
- [src/commands/groove_ab.rs](src/commands/groove_ab.rs) : commande `lso.exe groove-ab`, comparaison
  hors-ligne en lecture seule entre l'entrée/durée enregistrée et le détecteur Case I courant
  sur les `datums` JSON v3. Elle rejoue exactement la géométrie disponible, mais ne peut pas
  reconstruire un UTC de capture, les RPC/événements ni les vitesses absentes de `datums`.
- [src/mission_weather.rs](src/mission_weather.rs) : source météo unique du classement
  Case I/II/III (`docs/CASE_RECOVERY_DETECTION_PLAN_2026-09-26.md`, phase 1). Envoie un chunk Lua
  fixe en lecture seule (`MISSION_WEATHER_LUA`, `snippet_version` 1) via `CustomService.Eval`
  ([src/client/custom_client.rs](src/client/custom_client.rs)) et parse strictement la réponse :
  nuages (preset, base, épaisseur, densité, `iprecptns`), brouillard ancien, `fog2` brut et son
  `mode`, brouillard runtime `world.weather`, visibilité, poussière, météo dynamique
  (`atmosphere_type`), date mission, `start_time` et `timer.getAbsTime()`. Une valeur de mauvais
  type ou hors plage devient absente avec un `WeatherFieldIssue` ; `PERMISSION_DENIED` (Eval
  désactivé), `UNIMPLEMENTED`, timeout, erreur de script ou réponse non conforme donnent
  `MissionWeatherQuery::Unavailable` avec une raison typée, jamais une erreur. Aucune logique de
  cas dans Lua et aucune interprétation dans ce module. Appelé par `lso weather` et par
  l'enregistrement live, hors boucle d'échantillonnage ; il ne change aucune note. Exige `evalEnabled = true` côté serveur (activé sur le
  serveur de production). Seules les valeurs runtime (`world.weather`) décrivent le brouillard
  présent : les drapeaux mission (`enable_fog`, `fog2`) ne sont pas fiables, DCS appliquant le bloc
  `fog` hérité malgré `enable_fog = false` en l'absence de `fog2` (observé sur le serveur dédié :
  brouillard réel de 2 000 m). Sans brouillard, les deux valeurs runtime valent exactement 0 (un
  relevé, C7-a, `Weather/weather-20261025-220627-case3-check.json`). `--carrier` doit porter le nom
  d'unité DCS exact (`CVN-72`), sinon `missing_carrier_position` et cas `indeterminate`.
  LSO ne dépend d'aucun outil météo tiers (DCS-Dynamic-Weather compris) : il lit uniquement ce que
  DCS rapporte.
- [src/commands/weather.rs](src/commands/weather.rs) : commande `lso.exe weather [--raw]
  [--output <fichier>] [--carrier <unité>]`, dump JSON en lecture seule de cette source (avec
  `captured_unix_ms`) et, avec `--carrier`, de l'évaluation `recovery_case` à la position du
  porte-avions, avec les minima NATOPS du type de navire (`UnitService.Get` ; ceux du porte-avions
  si le type est inconnu), pour le test de fumée live et les missions de calibration ; `--output` écrit un
  nouveau fichier, jamais un fichier existant, car les logs partagent stdout.
- [src/recovery_case.rs](src/recovery_case.rs) : classificateur pur du cas ordonné (phase 2 du
  plan). Règle ED `dcs-ed-statement-v1` : Case III si nuit (« dark »), densité > 8 avec plafond
  < 1 000 ft ou précipitation, ou brouillard < 5 NM ; sinon Case I si densité < 6 ou plafond
  > 1 000 ft ; sinon Case II. Diagnostic NATOPS `natops-minima-v1` (00-80T-105 §4.2/§6.4, D6) :
  Case III de nuit (coucher + 30 min à lever − 30 min), plafond < 1 000 ft ou visibilité < 5 NM ;
  sinon Case I si plafond ≥ 3 000 ft ; sinon Case II ; jamais utilisé pour choisir un détecteur ni
  une note. Sur un navire V/STOL (`NatopsRule::for_ship`), règle `natops-vstol-minima-v1` (NAVAIR
  00-80T-111 §6.3.1, §6.4.1, §6.5.1) : mêmes minima météo et même fenêtre de nuit, mais la nuit
  n'est Case III que sans NVG, que LSO ne peut pas connaître. De nuit au-dessus des minima du
  Case II, `natops.case` vaut `indeterminate` (`night_vision_aid_unknown`) et
  `natops.night_readings` donne les deux lectures, `aided` (la météo seule) et `unaided` (`III`) ;
  sous ces minima, Case III dans tous les cas ; de jour, comme un porte-avions. La règle ED, donc
  `ordered`, est la même pour tous les navires : aucune donnée DCS ne montre
  que le Marshal annonce un cas pour le Tarawa (ses phrases ne nomment que les CVN-68 à 77). Le
  libellé affiché (`RecoveryCaseReport::label`, Discord et PNG) la suit ; sur un navire V/STOL, quand
  la nuit seule donne le Case III, il ajoute le cas permis sous NVG, lu dans `aided` : « Case III
  (night), or Case I with NVG » (ou `Case II`). Logique à trois valeurs : une raison Case III suffisante décide seule, toute autre
  entrée inconnue donne `indeterminate`. Position du soleil par les équations NOAA à la position du
  porte-avions, décalages UTC par théâtre repris de MOOSE. Hypothèses `PROJECT-DERIVED` à calibrer,
  sérialisées dans `assumptions` : « dark » = soleil sous −6°, densité d'un preset = description
  METAR d'ED de sa couche basse (FEW 2, SCT 4, BKN 7, OVC 9, moyenne pour une paire), plafond d'un
  preset = base mission + décalage de sa couche basse couverte, brouillard absent quand la valeur
  runtime est nulle, table UTC MOOSE. Plafond arrondi au pied (304,8 m = 1 000 ft exactement).
  `RecoveryCaseReport` résume les évaluations début de tentative / entrée en groove (préférée).
- [src/cloud_presets.rs](src/cloud_presets.rs) : table embarquée `data/dcs_cloud_presets.json`
  (106 presets, DCS 2.9.29.27468), générée hors ligne depuis `Config/Effects/clouds.lua` par
  [src/commands/cloud_presets.rs](src/commands/cloud_presets.rs) (`lso.exe cloud-presets`) avec
  un lecteur Lua minimal ; `coverage` est un paramètre de rendu (≤ 0,9 même pour « Overcast »,
  1,1 pour `clouds10`), jamais une fraction de ciel.
- [src/flown_approach.rs](src/flown_approach.rs) : approche volée (phase 5) — `straight_in` si un
  segment continu ailes à plat (|gîte| ≤ 10°), inbound, sur l'axe (|lineup| ≤ 5°), sans trou
  > 1 s, commence au-delà de 2 NM et atteint 3/4 NM ; sinon `overhead_pattern` si l'entrée en
  groove Case I est confirmée ; sinon `unknown`. Le `straight_in` prime sur une confirmation
  Case I tardive. V/STOL (`classify_vstol_flown_approach`, `TrackResult::flown_approach`) : c'est
  l'entrée du groove noté (`vstol_assessment.groove.entry`) qui répond, roll-out Case I ou
  straight-in Case III, même règle ; tout l'enregistrement ne le peut pas, l'IA survolant d'abord
  le navire tout droit. `longest_straight_segment` y est le segment qui contient cette entrée.
  `approach_does_not_match_ordered_case` quand l'approche contredit le cas ordonné ; jamais une
  pénalité. En V/STOL (`vstol_approach_mismatch`), la nuit seule ne contredit aucune approche : un
  circuit ordonné Case III pour la seule obscurité donne `mismatch` absent (`null`), un straight-in
  de nuit `false`. Sur les corpus locaux (`groove-ab`) : le
  straight-in du 20 septembre 09:25 est `straight_in`, les passes Case I `overhead_pattern`.
- Enregistrement live (`record_recovery.rs`) : hors `--positions-only`, deux requêtes météo en
  tâches tokio séparées (première position porte-avions, entrée en groove), jamais attendues dans
  la boucle 10-20 Hz, jointes à la publication ; JSON `recovery_case`, SQLite migration 9
  (`ordered_case`, `natops_case`, `night`, `flown_approach`), champ Discord « Recovery » et libellé
  PNG après l'avion, omis quand le cas est indéterminé. Aucune règle de notation ne lit ce bloc.
  Exercé live : trois passes Case I de jour le 27 septembre 2026, deux (WO, bolter) le 23 octobre
  et un straight-in Case III de nuit le 25 octobre (voir "Gates, outcomes et câble").
- [src/tasks/detect_recovery_attempt.rs](src/tasks/detect_recovery_attempt.rs) : détecteur par
  paire, vérifié toutes les 2 s. Enveloppe de repérage d'un début d'approche (`is_recovery_attempt`)
  : altitude avion `<= 1100 ft`, distance au porte-avions `<= 3.5 NM` et `> 200 m` (exclut un avion
  déjà posé/en train de décoller ; la distance est prise au centre du navire, et un AV-8B posé
  n'importe où sur le pont du Tarawa, long de 252 m, en reste à moins de 200 m). Volontairement sans vérification de cap pointé vers le
  porte-avions ni d'hémisphère arrière : pendant le break, l'avion est abeam avec le nez perpendiculaire
  à la BRC, et le circuit "overhead" place l'avion devant le porte-avions (initial/break) — ces deux
  vérifications excluraient de vraies approches légitimes.
- [src/telemetry.rs](src/telemetry.rs) : politique de fraîcheur monotone, skew, extrapolation et
  reset après coupure — voir "Contrat de télémétrie" plus bas pour les seuils exacts.
- [src/grading.rs](src/grading.rs) : score projet CATOBAR, moteur d'épisodes commun et ancienne
  note V/STOL des portes — voir "Gates, outcomes et câble" plus bas.
- [src/vstol_phases.rs](src/vstol_phases.rs) : série V/STOL continue dans le repère du navire,
  détecteur de phases pur et mesures par phase — voir "Phases V/STOL" dans "Gates, outcomes et
  câble".
- [src/vstol_grading.rs](src/vstol_grading.rs) : notation V/STOL par épisodes, pure, note de
  production V/STOL — voir "Notation V/STOL par épisodes" dans "Gates, outcomes et câble".
- [src/db.rs](src/db.rs) : migrations additives et persistance privée idempotente — voir
  "Persistance et atomicité" plus bas.
- [src/metrics.rs](src/metrics.rs) : instrumentation RPC/stream/queue/IO/rendu — voir
  "Observabilité runtime" plus bas.
- [src/status_file.rs](src/status_file.rs) : fichier témoin `lso.status.json` de `lso run`, lu
  par la page de réglages — voir "Fichier de réglages" plus bas.
- [src/config.rs](src/config.rs) : fichier de réglages optionnel [lso.toml](lso.toml) — voir
  "Fichier de réglages" plus bas.
- [src/draw.rs](src/draw.rs) : rendu PNG (approche + pattern), déporté en `spawn_blocking`. Le
  pattern est segmenté aux retournements approche/départ confirmés (>150 m) et aux discontinuités ;
  la branche contenant l’entrée en groove, ou le touchdown/la plus récente en fallback, conserve
  les couleurs AoA, tandis que les branches antérieures sont atténuées et jamais reliées entre elles.
  Style repris de l'Ouija Board et du greenie board du site ESF
  ([src/draw/theme.rs](src/draw/theme.rs)) : page marine à grille, panneaux à coins coupés et
  crochets, en-tête (pilote, avion et cas, issue `pilot_facing_outcome`, badge de note dans la
  couleur du greenie board, points, mention d'évaluation partielle), une carte par porte, notes
  (trace en fragments, spot V/STOL, approche V/STOL notée par l'arrière), « WHY THIS GRADE » avec `grade_reason` coupé entre les mots sur
  autant de lignes qu'il faut (`shown_reason`, CATOBAR et V/STOL ; absent quand `NC` a remplacé la note
  mesurée, que la raison explique encore), légende AoA. Chaque PNG est rendu dans un tampon mémoire ;
  seul le symbole de note reçoit un halo (dessiné sur noir, trois flous en boîte de rayon 5,
  ajouté avec un gain de 1,35). Les trajectoires n'en ont pas, à la demande de l'utilisateur :
  il gênait la lecture des écarts. Image d'approche de 1 048 px de large, graphiques toujours à 1 000 px (calibration
  du Tarawa en pixels inchangée). Pattern à la même échelle sur les deux axes (760 × 912 px pour
  5 × 6 NM, image 896 × 1 142 px), anneaux ¼/½/¾ NM tracés à leur vraie distance. Textes en
  Orbitron (libellés et symboles de note, ASCII seulement) et Manrope (le reste, nom de pilote
  compris), intégrés depuis [fonts/](fonts/README.md) (OFL), dessinés par `ab_glyph` avec leur
  approche latérale ; `plotters` est compilé sans police système (`default-features = false`,
  fonction `ab_glyph`), les graduations d'axes passant par les mêmes polices enregistrées. Les
  sprites CATOBAR `carrier-side.png`/`carrier-top.png`, au fond gris `#1F2937` figé, sont
  recolorés vers le fond des panneaux au rendu ; les sprites Tarawa sont composés sur ce fond.

Le collecteur source bufferisé Lua/DCS-gRPC **est implémenté et actif par défaut**
(`--position-source buffered`) : `PositionCollector` consomme
`RecoveryService.ReadRecoveryTelemetry` par lots incrémentaux (`after_sequence`), plutôt que deux
`GetTransform` concurrents. Le polling unary (`--position-source unary`) reste disponible comme
rollback explicite. Côté fork, `Read` purge du ring les séquences acquittées par le
`after_sequence` de la lecture suivante (jamais le lot en cours) ; le bloc `diagnostics` est
renvoyé au maximum 1×/s (`recoveryTelemetry.diagnosticsIntervalSeconds`, défaut 1.0) ; la table
`telemetryObservationErrors` est bornée à 128 entrées (FIFO) — voir `docs/recovery_telemetry.md`
du fork pour le détail à jour.

## Contrat de télémétrie

Contrat `telemetry-contract-v1`, PROJECT-DERIVED :

- cadence cible 10-20 Hz selon la source, `MissedTickBehavior::Skip` ;
- skew <=100 ms : direct ;
- 100<skew<=300 ms : extrapolation de position seulement avec historique valide/frais ;
- skew >300 ms : invalide ;
- gap/source age >300 ms : warning et bracket gate invalide ;
- gap de capture >1 000 ms **à l'intérieur d'une gate/du groove noté** : `TelemetryGap`, télémétrie
  de notation incomplète, aucun point (`telemetry_gap_only_invalidates_the_scored_segment`,
  `src/track.rs`) ;
- le même gap >1 000 ms **hors du segment noté** (pattern/break avant le groove) reste un
  diagnostic conservé, sans invalider la note à lui seul ;
- watchdog sans progression source : 2 s en unary ; en bufferisé, récupération jusqu'à une seconde
  avant la rétention annoncée par le ring, bornée entre 2 et 30 s ; une reprise contiguë ne crée
  aucune perte, tandis qu'une perte explicitement rapportée reste bloquante si elle touche le segment ;
- reset de l'aligneur après erreur ;
- timestamps DCS, réception Unix et horloge monotone distincts.

La santé distingue explicitement :

- `capture_gap_*` : espacement du temps de capture source ;
- `delivery_age_*` : âge du snapshot lorsqu'il est livré/lu ;
- `observed_reader_sequence_losses`/`reader_sequence_contiguous` : pertes réellement observées par
  le curseur lecteur ;
- `source_ring_capacity_evictions`/`source_ring_retention_evictions` : churn/évictions internes du
  ring, jamais assimilés seuls à des snapshots perdus.

Pour la source bufferisée, `delivery_age_ms` reste toujours une métrique de santé et un avertissement,
mais n'est jamais à lui seul une cause d'invalidité : seuls le temps de capture, le skew et les pertes
lecteur prouvées décident de la couverture. La politique unary conserve son contrôle d'âge source.

Le rapport porte `assessment_scope` (`full`, `partial`, `outcome_only`, `none`),
`observed_from_distance_m`, `missing_coverage`, `points_eligible` et `fallback_source` (`project`,
`dcs_lqm`, `geometry`, `none`). Une évaluation partielle conserve le grade d'approche mesuré mais
n'accorde aucun point ; l'issue et le `WIRE#` DCS restent indépendants. Les mêmes informations sont
persistées par migrations SQLite additives et exposées par le board.

Les champs legacy `sample_gap_ms`, `gap_*`, `overflow_count`, `capacity_overflow_count` et
`lost_snapshots` restent sérialisés pour compatibilité. `sample_gap_ms`/`gap_*` gardent la valeur la
plus défavorable entre capture et livraison ; `capture_gap_*` et `delivery_age_*` sont la source à
utiliser pour les distinguer. Les observations unité invalides du buffer conservent individuellement séquence,
`capture_tick`, `capture_time_dcs` si fini, côté avion/navire, code+nom de statut source,
`source_read_time_dcs` et `received_unix_ms`. L'attribution et l'effet sur le verdict sont décidés
dans `Track::finish()`, jamais à la réception. Avant groove et après touchdown restent diagnostiques.
Dans le segment noté, une seule séquence invalide peut rester diagnostique uniquement si les deux
séquences valides immédiatement adjacentes, leurs `capture_tick` strictement ordonnés et leurs temps
source prouvent un intervalle total `<=300 ms` (`assess_invalid_source_observation_coverage`). Un
trou court sur une porte est traité comme ailleurs, en CATOBAR comme en V/STOL : les deux notes se
lisent sur des séries continues, où le bracket d'une porte n'est qu'un intervalle parmi d'autres.
Les séries, intervalles plus longs et bornes incohérentes/manquantes produisent `InvalidTelemetry`. Si `capture_time_dcs` manque, les voisins séquence/tick/temps peuvent
borner prudemment le segment sans fabriquer d'instant exact ; sinon l'attribution reste
`indeterminate_missing_source_time` et bloquante. Le temps Unix de réception n'est jamais substitué.
Chaque observation sérialise `attribution_basis`, les bornes/les séquences voisines disponibles,
`coverage_gap_ms`, `verdict_effect` et `affects_scoring`; les compteurs agrégés distinguent hors
segment, trou court couvert et trou bloquant. Cette tolérance ne crée ni position ni échantillon de
trajectoire.

Le corpus humain F-14B(U) du 8 septembre 2026 (28 rapports) découple capture et livraison : capture
source à 20 Hz (`capture_gap_max_ms = 50`), aucune perte de séquence lecteur malgré 81 196 évictions
internes du ring, mais livraison tardive (p95 650 à 880 ms, maximum 1 030 ms). La cause, et l'effet
d'un run sans `-vv`, restent à isoler dans [tasking-roadmap.md](tasking-roadmap.md).
Des rotations répétées du watchdog indiquent un producteur silencieux ou un canal gRPC dégradé, pas
une raison d'augmenter ce délai de 2 s sans mesure préalable.

## Gates, outcomes et câble

Sources `OFFICIAL` utilisées pour le vocabulaire/les symboles (jamais pour les formules/seuils
géométriques ni le bonus V/STOL A/B/C/D, tous `PROJECT-DERIVED`) : NAVAIR 00-80T-104 (1 mai 2009)
§6.3.2 (terminologie touch-and-go), §6.6.4 (contexte foul-deck waveoff) et §11.4.1 (symboles de
note) ; NAVAIR 00-80T-105 §6.2.4.2/6.2.4.3 (groove Case I) ; NAVAIR 00-80T-111 (15 décembre 2004)
chapitre 23 et fiches A-5/A-9 (phases V/STOL, évaluation humaine hover/cross/VL/puissance/
assiette/spot/cap relatif).

Copies PDF locales de ces manuels, dans le dossier `.ignore/` (local, ignoré par git) :
`LSO-NATOPS-MAY09.pdf` (NAVAIR 00-80T-104), `CV-NATOPS-JUL09.pdf` (NAVAIR 00-80T-105 ; §4.2 et
§6.4 donnent les minima Case I/II/III et la fenêtre de nuit),
`00-80T-111 - VSTOL Shipboard and LSO Manual Jul2004 1Mb.pdf` (NAVAIR 00-80T-111 complet, texte
extractible ; §6.3 décrit le circuit Case 1 V/STOL, §16.7 l'échelle de points, la figure 23-1 les
symboles), `AV8-CASE-I-II-III.pdf` (extrait du chapitre 6 du même manuel, procédures de recovery
Case I/II/III V/STOL — images), `AV8-CVN-SPOT.pdf` (diagramme de référence des spots de pont
AV-8B — image, sans texte extractible) et `NAVMAC 3500.51B W CH 1.pdf` (manuel T&R AV-8B,
NAVMC 3500.51B Ch 1 de 2014 ; aucune tolérance de notation, seulement une moyenne de passe de 2,5
exigée en FCLP d'école). **Ces PDF
sont des documents doctrinaux de référence, pas une spécification du projet** : ils ne servent qu'à
vérifier, ponctuellement et manuellement, qu'une règle `OFFICIAL` citée dans ce fichier correspond
bien à la doctrine réelle — jamais à en extraire de nouveaux seuils numériques pour le grading sans
une décision explicite de l'utilisateur, et jamais à les traiter comme une source de vérité sur
l'état du code (voir "Règles de vérité" plus haut).

- Gates : 3/4 NM 1 389 m, 1/2 926 m, 1/4 463 m.
- États : `Missing`, `Late`, `Invalid`, `Valid`.
- Validité : deux samples inbound encadrants, temps croissant, bracket <=300 ms, skew <=300 ms,
  phase/altitude admissibles. `GateQuality` conserve aussi les temps source des deux extrémités
  (diagnostic). Si l'objet gate ponctuel manque ou n'est pas valide, mais que deux échantillons
  adjacents de la trajectoire continue encadrent réellement sa distance, sont
  valides/inbound/chronologiques et séparés de `<=300 ms`, leur bracket établit la couverture de
  la porte sans inventer de position (`recover_gate_coverage_from_trajectory`, `src/track.rs`) ;
  `GateQuality.reason = "covered_by_continuous_trajectory"` et
  `GateQuality.coverage_source = "continuous_trajectory_bracket"` conservent cette provenance et
  l'amplitude reste celle des échantillons continus mesurés.
- Couverture de la finale CATOBAR (`catobar_final_coverage`, `FinalCoverage`, `src/track.rs` ;
  JSON `final_coverage`) : une passe CATOBAR est notable quand sa trajectoire continue, de
  l'entrée en groove à son dernier échantillon, arrive à 463 m ou moins du point de toucher
  (`no_sample_inside_quarter_nm` sinon), avec des temps strictement croissants
  (`non_increasing_sample_time`) et sans intervalle de plus de 300 ms entre deux échantillons
  (`SAMPLE_GAP_WARNING_MS`, la limite d'un bracket de porte ; `capture_gap_over_300_ms`). Aucune
  condition sur la distance de départ : une entrée en groove sous 1/2 NM reste notable (35 des
  134 trajectoires CATOBAR locales commencent sous 926 m). Échec : cause `insufficient_coverage`
  (`Completeness::InsufficientCoverage`, priorité de `insufficient_gates`), aucun point, raison
  pilote `Grading unavailable: the recorded approach stopped … m from the touchdown point…` ou
  `…has a … ms hole near … m…`. Les portes ponctuelles ne décident plus de l'éligibilité, ni du
  Cut, ni de la bande `_OK_` dès qu'une trajectoire existe ; elles restent mesurées, affichées et
  sérialisées (avec leur raison de refus). **Sans trajectoire** (rapport antérieur rejoué, finale
  sans entrée en groove), `basis = "gates"` : la règle des portes s'applique —
  trois portes valides et ordonnées, la 3/4 NM seulement si elle suit l'entrée en groove
  (`GateDeviations::three_quarter_counts`/`all_valid`) ; échec `insufficient_gates`. Sur le
  corpus local (454 rapports CATOBAR), aucune trajectoire n'a d'intervalle de plus de 300 ms, une
  seule s'arrête avant 463 m (Ghost-72, 12 septembre 2026, déjà `NC`) et aucune note ne change.
  Décision utilisateur du 21 décembre 2026, `PROJECT-DERIVED`. V/STOL n'a pas de
  `final_coverage` : sa couverture est celle de la notation par épisodes (groove, phases, contact,
  spot ; voir "Notation V/STOL par épisodes") et ses portes ne sont que des mesures ; `lso.exe
  cadence-ab` ne juge aucune éligibilité. La revue humaine de sécurité des écarts de base/finale
  reste ouverte dans [tasking-roadmap.md](tasking-roadmap.md).
- Démarrage à l'intérieur : `Late`, jamais de donnée inventée.
- Formule au seuil `x` : `ideal_alt = base_alt + x * tan(pente_avion)` ;
  `gs_deg = atan2(observed_alt - ideal_alt, x)` ; `lineup = atan2(écart_latéral, x)` (voir
  "Near-touchdown geometry" plus bas pour le cas `x` proche de zéro).
- Entrée en groove Case I CATOBAR (`entered_groove`) : une machine à états pure
  (`CaseIGrooveDetector`, `src/track.rs`) observe d'abord le côté bâbord du pattern, arme le dernier
  virage seulement sur l'approach side (`x > 0`), sous `600 ft` relatifs, pendant une progression
  inbound et avec `|bank| > 10°`, puis confirme le roll-out lorsque `|bank| <= 10°` et l'inbound
  persistent pendant `0,75 s` de temps source continu. Un gap de capture `>300 ms` remet la
  confirmation à zéro ; un retour/non-progrès de temps ou une branche repartie de plus de 150 m
  réinitialise l'état de branche. La distance de 3/4 NM n'est pas un prérequis CATOBAR : un
  roll-out réel peut être détecté plus loin. L'entrée ou le franchissement du corridor bâbord
  `-0,75°` est conservé comme indice, jamais comme obligation : undershoot restant à bâbord et
  overshoot traversant l'axe restent admissibles. Lineup `±2°`, route `±10°` et tendance lineup
  `±0,5°/s` restent dans les diagnostics legacy mais leurs booléens `*_blocks_entry` valent faux.
  La trajectoire continue commence au sample de confirmation et sérialise aussi la route sol ; ces
  écarts ne changent aucune règle de grading mais deviennent visibles dès le roll-out physique.
  `groove_entry` sérialise additivement instant de confirmation, début du roll-out, distance,
  altitude relative, lineup, bank, route, progression inbound, côté d'approche, durée/nombre de
  samples, franchissement éventuel du corridor, motif d'armement, trigger et seuils effectifs. Les
  champs legacy `stability_duration_s`/`stability_sample_count` désignent la durée et le
  nombre de samples de confirmation du roll-out, pas une stabilité lineup/route/tendance. Le
  contrat RPC ne fournit pas d'ancre exacte DCS→UTC : `utc_mapping_status` l'indique et le temps
  Unix de réception reste distinct. `groove_entry.trigger` vaut `CASE_I_GROOVE_TRIGGER`
  (`case_i_port_final_turn_rollout_sustained`) pour cette entrée ; V/STOL entre en
  groove dans la boîte `x <= 3/4 NM`, altitude `<=300 ft`, lineup `<=±10°`.
- Entrée en groove Case III CATOBAR (straight-in, phase 6 du plan de détection du cas) :
  `CaseIIIGrooveDetector` (`src/track.rs`) tourne à côté du détecteur Case I, en live comme en
  rejeu (`replay_gate_trajectory_and_groove`, donc `groove-ab`/`cadence-ab`), avec exactement la
  règle `straight_in` de `src/flown_approach.rs` : segment continu ailes à plat (|gîte| ≤ 10°),
  inbound, sur l'axe (|lineup| ≤ 5°), sans trou de capture > 1 s, commencé au-delà de 2 NM ; le
  groove commence au premier sample de ce segment sous 3/4 NM (ball call aux minima d'approche,
  NAVAIR 00-80T-104 §6.6.3.1). Aucun virage requis ; lineup et glideslope à cet instant sont des
  diagnostics non bloquants, comme pour le roll-out Case I. Le premier détecteur qui confirme
  possède le groove (un vrai straight-in ne peut pas confirmer Case I d'abord, faute de virage
  sous 600 ft) ; en rejeu, une confirmation Case I ne remplace pas une entrée Case III.
  `groove_entry` porte alors `trigger = "case_iii_straight_in_three_quarter_nm"`,
  `approach_side = "straight_in"`, `last_turn_arm_state = "not_required"`, et
  `rollout_started_at_dcs`/`stability_*` décrivent le début et la longueur du segment droit.
  `GateDeviations::case_iii_straight_in` (sérialisé seulement si vrai) passe à vrai : la porte
  3/4 NM compte toujours (`three_quarter_counts`) et `_OK_` ne
  dépend pas du temps de groove 15-18 s (décision D3, amplitude seule). Zones et fenêtres de
  correction `project-derived-v7` identiques au Case I à partir de 3/4 NM. Une seule validation live
  (C9-a, 25 octobre 2026, nuit, F-14B(U) sur CVN-72, `LSO-20261025-214406-…`) : entrée à 1 388,5 m,
  trois portes mesurées, cas ordonné `III`, `flown_approach = straight_in`, `mismatch = false`, note
  `(OK)`, `WIRE# 4` DCS et Rust concordants. C9-b à C9-g et la comparaison à un LSO humain restent
  ouverts. `PROJECT-DERIVED`.
- Franchissement du seuil de pont (`crossed_deck_threshold`, distingue `Bolter` de `WO?`) : ne se
  déclenche que si l'avion est proche du niveau du pont au moment du franchissement
  (`DECK_CROSSING_ALT_CAP_FT = 50 ft`, relatif au pont, crosse comprise) — sinon `WaveoffUnknown`.
  Un franchissement sans aucun événement DCS corrélé (`Land`/`RunwayTouch`) doit en plus prouver un
  contact réel avant de conclure `Bolter` (`deck_crossing_confirmed_contact`, hauteur de crosse au
  franchissement `<= DECK_CONTACT_CONFIRMATION_ALT_M = 1,0 m`) ; sinon `WaveoffUnknown` : les 50 ft
  n'excluent qu'un survol haut, pas un survol bas sans contact. Séparément,
  `Track::finish()` refuse un `Bolter` déduit de la seule géométrie (aucun événement de toucher
  corrélé, `landing_time` absent) si le LQM DCS ouvre sur `GRADE:WO` ou `GRADE:OWO`
  (`dcs_grade_is_waveoff`) : l'issue devient `WaveoffUnknown`. Un `Bolter` appuyé sur un toucher
  corrélé est conservé. Ces règles restent non revalidées en mission live — voir
  [tasking-roadmap.md](tasking-roadmap.md).
- Remises de gaz : l'issue et la note sont deux niveaux distincts. L'issue reste
  `Grading::WaveoffUnknown` dans tous les cas ; seule la note (`PassGrade`) nomme l'initiateur, et
  uniquement d'après l'étiquette de note du LQM DCS (`dcs_waveoff_initiator`,
  `apply_dcs_waveoff_initiator`, `src/grading.rs`), jamais d'après la trajectoire. `grade_reason`
  suit la note : `dcs_waveoff_reason` donne la même phrase en CATOBAR et en V/STOL :

  | LQM DCS | Note | Points | `cause` | Issue affichée |
  |---|---|---:|---|---|
  | `GRADE:WO` | `WO`, ordonnée par le LSO DCS | 1.0 | `dcs_lso_waveoff` | `Waveoff — ordered by the LSO (DCS)` |
  | `GRADE:OWO` | `OWO`, décision du pilote | aucun | `dcs_own_waveoff` | `Own waveoff (DCS)` |
  | autre ou absent | `WO?` | aucun | `go_around_initiator_unknown` | `Waveoff/Go-around — initiator unknown` |

  Ces causes ne valent que si la complétude est `Complete`. Sinon (finale non couverte jusqu'à
  1/4 NM, trou de télémétrie...), `cause` porte la raison technique et aucun point n'est
  accordé : un `WO` parti avant 463 m garde son symbole mais perd son point. DCS n'émet
  cette étiquette que pour un pilote ayant fait son check-in auprès de l'ATC du navire ; son
  absence ne dit rien de l'initiateur.
- Un LQM matching ouvrant sur `GRADE:WO` ou `GRADE:OWO` établit immédiatement `WaveoffUnknown` si
  aucune issue n'est déjà retenue (`set_dcs_grading`, `src/track.rs`). La collecte
  conserve la fin de trajectoire puis se ferme par le garde géométrique normal lorsque la distance
  au point de toucher regrossit de plus de 150 m. Le détecteur peut alors créer une nouvelle `Track`
  pour le circuit suivant : LQM, groove, gates, touchdown et franchissements de brins ne traversent
  jamais deux passes. `event_correlation.outcome_confirmed` vaut vrai pour ce waveoff explicitement
  attesté par DCS, mais reste faux pour une remise de gaz déduite de la seule géométrie. La
  séparation est validée live pour `GRADE:WO -> trois T&G -> WIRE# 2` ; deux waveoffs consécutifs
  ne sont couverts que par un test déterministe.
- Contact avec le pont après un appel waveoff DCS : un toucher corrélé remplace l'issue waveoff, et
  la passe (trap, bolter ou touch-and-go) est notée sur l'approche volée, un LSO humain pouvant
  passer outre l'appel de DCS. `grade_reason` mentionne seulement l'appel (`DCS called a waveoff on
  this pass (...)`).
- Pattern waveoff `WO(P)` (`PassGrade::PatternWaveoff`), CATOBAR uniquement : issue `ApproachOnly`
  (gate 1/2 ou 1/4 NM capturée, aucune issue établie) sans entrée en groove. Les gates ayant été
  lues en virage, aucune note d'approche n'est calculée et aucun point n'est accordé. Issue
  affichée : `Pattern waveoff — no roll-out on final` ; `cause` vaut
  `pattern_waveoff_no_groove_entry` si la complétude est `Complete`, sinon la raison technique
  (souvent `insufficient_gates`, les trois gates étant exigées sans entrée en groove).
- Déclencheur commun touch-and-go/Bolter : la distance au point de toucher atteint un minimum puis
  regrossit de plus de 150 m (`src/track.rs`) — l'avion a touché puis est reparti sans s'arrêter.
  Seule la position de crosse à cet instant distingue ensuite les deux issues.
- Touch-and-go (CQ, crosse relevée volontairement) vs `Bolter` (`Track::calibrated_hook_state`,
  `src/track.rs`) : distingués par la position de crosse lue depuis DCS
  (`UnitService.GetDrawArgumentValue`, `AirplaneInfo::hook_draw_argument`), jamais déduits du
  comportement seul. Index par type : F/A-18C et VNAO T-45 = 25, F-14A/F-14B/F-14B(U) = 1305
  (`F14_HOOK_DRAW_ARGUMENT`, `src/data.rs`) ; AV-8B = aucun (pas de crosse pour ce workflow). Seuils
  d'interprétation `<= 0.2` = up, `>= 0.8` = down. L'état commandé est lu sur la dernière suite
  stable d'au plus 3 s (`HOOK_BASELINE_WINDOW_S`) d'échantillons en groove finissant 1,5 s
  (`HOOK_BASELINE_GUARD_S`) avant la première preuve de contact (toucher corrélé, franchissement du
  seuil de pont ou contact géométrique de la crosse), ce qui exclut l'excursion de la crosse pendant
  l'arrêt. Sans échantillon antérieur à cette garde, les échantillons en groove pris avant le premier
  contact servent de repli. Stabilité exigée : 3 échantillons/0,4 s pour "up", 2/0,2 s pour "down"
  (barre plus haute pour "up", qui transforme le verdict par défaut `Bolter` en `TouchAndGo`).
  Polarité (`HookObservation::polarity`) : F/A-18C confirmée sur corpus
  (`"fa18c_zero_up_one_down_test_corpus"`), T-45 et F-14B(U) confirmées en live dans les deux sens
  (`"zero_up_one_down_confirmed_live_20260905"`), F-14A/F-14B supposée, non vérifiée
  (`"assumed_zero_up_one_down_pending_live_validation"`). Sans index connu pour un type (ou lecture
  ambiguë/instable), le résultat reste `Unknown` → `Bolter` par défaut, jamais `TouchAndGo` inventé.
  L'échantillonnage de crosse est un sampler indépendant, hors du chemin critique 10-20 Hz de
  position : défaut 4 Hz / timeout 300 ms, configurable dans 2-4 Hz / 250-300 ms
  (`--hook-sampling-hz`, `--hook-timeout-ms`) ; `--legacy-inline-hook-sampling` active un
  échantillonnage bloquant inline, rollback A/B (voir "Observabilité runtime").
- Géométrie 3D du point de crosse F-14 (`F14_HOOK`, `src/data.rs`, toutes variantes) : la position
  extraite via ModelViewer2 place le point de crosse ~0,8-1,1 m sous le niveau réel du pont au
  roulage (le T-45 ne présente pas ce biais). `F14_HOOK` porte donc une correction verticale
  empirique `F14_HOOK_VERTICAL_CORRECTION_M = +1,0 m`, `PROJECT-DERIVED`, confirmée live pour le
  F-14B(U) uniquement ; à vérifier sur F-14A/F-14B et à remplacer par une remesure ModelViewer2.
- Grading CATOBAR v7 (`GRADING_VERSION` = `project-derived-v13` dans
  `src/tasks/record_recovery.rs` ; v8 à v13 n'ont changé que V/STOL), pattern Case I et straight-in
  Case III : `compute_catobar_assessment_with_policy`
  (`src/grading.rs`) découpe la trajectoire continue, de l'entrée en groove au toucher, en épisodes
  sur trois axes indépendants (glideslope, lineup, AoA), puis lit la note du pire épisode dans la
  table de convention plus bas. La politique de production est `CatobarGradingPolicy::CONVENTION`
  (= `Default`) ; `Track::finish()` l'obtient par `from_settings`, qui ne fait varier que
  `touchdown_ends_correction_assessment` (voir "Fichier de réglages"). `BASELINE` et `PROTOTYPE`
  (gravité = niveau corrigé × poids de zone) ne servent qu'aux tests et aux colonnes de comparaison
  de `lso.exe grade-ab`. Zones, bandes, délais, table et interrupteurs sont tous
  **PROJECT-DERIVED** et attendent une confrontation à des appréciations de LSO humains.
  - Interrupteurs de `CONVENTION` : `lso_convention_table = true`,
    `touchdown_ends_correction_assessment = true`, `aoa_min_episode_duration_s = 1,0`,
    `aoa_requires_calibrated_type = true`, `aoa_large_error_deg = 2,0`,
    `aoa_large_min_duration_s = 1,0`, `aoa_oscillation_min_swing_deg = 1,0`,
    `series_ends_at_physical_touchdown = true`, `near_deck_reference_distance_m = 100,0`.
  - Séries notées : glideslope et lineup viennent de `trajectory_deviations`, l'AoA de `datums`
    (`x > 0`) entre le premier et le dernier échantillon retenu de cette trajectoire. Les trois
    séries s'arrêtent juste avant le toucher physique (`physical_touchdown_time`) : premier
    échantillon de la zone `RAMP` avec `alt_m <= 1,2 m` et `sink_rate_mps <= 1,5 m/s`, précédé dans
    la seconde d'un taux de chute `>= 2,0 m/s`. Les échantillons suivants, pris au roulage avant
    l'événement de toucher DCS, ne sont pas notés ; une passe encore en vol au point de toucher
    garde sa série entière.
  - Zones, selon la distance au point de toucher : `START` au-delà de 926 m, `MIDDLE` de 926 à
    463 m, `IN CLOSE` de 463 à 150 m, `RAMP` à 150 m ou moins (`LATE_WINDOW_DISTANCE_M`). La zone
    d'un épisode est celle de son pic.
  - Taille par échantillon (`none`, `small`, `medium`, `large`) : glideslope
    `<0,5 / <1,0 / <2,5 / >=2,5°` et lineup `<1,0 / <2,0 / <3,0 / >=3,0°` en valeur absolue ; AoA par
    `AirplaneInfo::aoa_rating` (`src/data.rs`) : `OnSpeed` nul, `SlightlyFast`/`SlightlySlow`
    petit, `Fast`/`Slow` moyen, et gros dès que l'échantillon est à 2,0° ou plus hors de la bande
    `OnSpeed`. Une suite d'échantillons AoA gros couvrant moins de 1,0 s est ramenée à moyen,
    échantillon par échantillon (`demote_short_gross_runs`). L'erreur AoA signée vaut zéro dans
    `OnSpeed`, est négative côté `Fast` et positive côté `Slow` ; son amplitude est la distance au
    bord `OnSpeed` le plus proche, trouvé par recherche sur `aoa_rating` (`normalized_aoa_error`).
    L'AoA seule ne produit jamais un Cut.
  - Près du pont : aucun échantillon de trajectoire sous `TRAJECTORY_MIN_DISTANCE_M = 3 m`
    (`src/track.rs`). `trajectory_deviation_angles_deg` calcule l'angle de pente contre
    `max(x, 75 m)` (`NEAR_TOUCHDOWN_ANGLE_REFERENCE_M`) et l'angle de lineup contre `max(x, 150 m)`
    (`NEAR_TOUCHDOWN_LINEUP_REFERENCE_M`) ; `trajectory_deviations[].lineup_deviation_m` garde
    l'écart latéral signé brut. Dans les 100 derniers mètres, le classificateur taille la pente par
    la hauteur qu'elle représente à 100 m (`near_deck_equivalent_deg` : erreur de hauteur retrouvée
    avec le dénominateur réellement employé, `max(x, 75 m)`, puis ramenée à 100 m) : les bandes
    `0,5/1,0/2,5°` y valent 0,87/1,75/4,4 m de hauteur jusqu'au toucher. Le lineup ne reçoit aucune
    seconde mise à l'échelle : ses bandes `1/2/3°` valent 2,6/5,2/7,9 m d'écart latéral, constants
    de 150 m au toucher. `peak_value` porte la valeur mesurée, `peak_normalized_error` l'erreur
    réellement classée.
  - Épisode (`GradingEpisode`, `build_axis_episodes`) : commence au premier échantillon non nul
    d'un axe, se ferme après deux échantillons nuls consécutifs (`EPISODE_STABLE_SAMPLES`) ou à la
    fin de la série, et n'est retenu qu'avec au moins deux échantillons non nuls
    (`PERSISTENCE_MIN_CONSECUTIVE_SAMPLES`) : une anomalie isolée est ignorée. Le pic est
    l'échantillon de plus grande taille puis, à égalité, de plus grande erreur absolue ; une
    égalité complète retient le premier. La correction est jugée sur ce qui suit le pic.
  - Qualité de correction, première règle satisfaite (`correction`, `correction_reason`) :
    1. `not_assessed` si l'épisode n'affecte pas la note (AoA non éligible, voir plus bas) ;
    2. `poor`, `repeated_significant_inversions` : au moins deux inversions de sens d'au moins
       0,3° (glideslope, lineup) ou 1,0° (AoA) ;
    3. `poor`, `aggravation_after_improvement` : taille repartie à la hausse après une
       stabilisation ;
    4. aucune amélioration, c'est-à-dire ni baisse d'une taille tenue deux échantillons, ni pente
       d'au plus `-0,075°/s` sur les 4 dernières secondes de l'épisode : `average`,
       `trajectory_ended_before_correction_could_be_assessed`, si l'épisode est encore ouvert au
       dernier échantillon de la série et que `touchdown_ends_correction_assessment` est vrai ;
       sinon `poor`, `no_real_post_peak_improvement` ;
    5. pic en `RAMP` avec moins de deux échantillons stabilisés : même partage, `average` avec le
       même motif, sinon `poor`, `ramp_correction_not_stabilized_before_trajectory_end` ;
    6. `good`, `post_peak_improvement_within_zone_deadline_and_stabilized` : baisse durable d'une
       taille dans le délai de la zone du pic (`START` 3,0 s, `MIDDLE` 2,5 s, `IN CLOSE` 1,5 s,
       `RAMP` 0,75 s), tenue au moins deux échantillons ;
    7. sinon `average`,
       `real_post_peak_improvement_late_incomplete_or_insufficiently_stabilized`.
  - Éligibilité AoA : un épisode AoA n'affecte la note que si la référence de vent est établie
    (sinon `diagnostic = aoa_reference_unavailable_no_grade_effect`), si le type porte
    `aoa_grading_calibrated = true` (F/A-18C, F-14A/B/B(U), T-45 ; sinon
    `aoa_reference_not_calibrated_for_type_no_grade_effect`) et s'il dure au moins 1,0 s (sinon
    `aoa_excursion_shorter_than_persistence_window_no_grade_effect`). Un épisode non éligible
    reste sérialisé avec `affects_grade = false` et une gravité effective nulle.
  - Gravité effective (`convention_effective_severity`) : lue dans la table de convention selon
    la taille du pic, la qualité de correction et la zone du pic, tôt (`START`, `MIDDLE`) ou tard
    (`IN CLOSE`, `RAMP`). Une correction `good` n'y compte comme bonne que si l'axe est revenu dans
    sa bande cible pendant deux échantillons (`return_to_none_delay_s` présent) ; sinon la table
    la lit comme `average`, sans changer le champ `correction`. La valeur sérialisée est 1,0
    (`OK`), 2,0 (`(OK)`) ou 3,0 (`--`), plus 0,0/0,1/0,2/0,3 de `START` à `RAMP` : ce dixième ne
    change jamais la note, il fait désigner l'épisode le plus tardif comme épisode décisif entre
    deux épisodes de même note. `corrected_severity` (taille −1/0/+1 selon la correction, bornée
    à 0..3) et `zone_weight` (1,0/1,2/1,5/2,0) restent sérialisés mais n'entrent pas dans
    `effective_severity`.
  - Note (`grade_from_episode_set`) : seul l'épisode éligible de plus grande gravité effective
    décide (à égalité, la plus grande taille de pic), sans somme entre axes : `<1,5` donne `OK`,
    `<3,0` donne `(OK)`, sinon `--`. Sans épisode éligible, `OK`. La raison pilote
    (`episode_reason`) s'écrit `<note>: <axe> <taille> en <zone>, <correction>.` : axe « écart de
    pente », « lineup », « AoA rapide » ou « AoA lent » ; taille « léger », « moyen » ou « gros » ;
    correction « corrigé rapidement après le pic et stabilisé », « correction réelle après le pic,
    mais tardive ou incomplète », « encore présent en fin de passe, sans avoir eu le temps de le
    corriger » (motif `trajectory_ended_before_correction_could_be_assessed`) ou « sans retour
    stable vers la cible après le pic ».
  - Cut de sécurité (`danger_cut_reason`), évalué avant le classificateur et prioritaire sur lui :
    glideslope strictement sous `GS_CUT_LOW_DEG = -2,5°` sur un seul échantillon continu à
    463 m ou moins (à la gate 1/4 NM seulement sans trajectoire) ; ou, sur au moins 3
    échantillons consécutifs
    (`DANGER_CUT_MIN_CONSECUTIVE_SAMPLES`) à 463 m ou moins, taux de chute
    `>= SINK_RATE_CUT_MPS = 8,0 m/s` ou gîte absolue `>= BANK_ANGLE_CUT_DEG = 30°`. Ces deux
    derniers seuils ne sont **pas chiffrés par NATOPS**, qui ne codifie `TMRD`/`W`/`TMA`/`DLW`/`DRW`
    que comme commentaires qualitatifs. `sink_rate_mps` = `d(altitude)/dt` entre deux échantillons
    continus consécutifs (positif = descend, `0,0` pour le premier) ; hors de ce Cut,
    `alt_m`/`bank_deg`/`sink_rate_mps` restent du contexte.
  - Rapport sans trajectoire continue (rejeu hors ligne d'anciens JSON) : `legacy_gate_only_grade`
    note sur les seules gates comptées, `--` si glideslope `>= 1,0°` ou lineup `>= 2,0°`, `(OK)` si
    glideslope `>= 0,5°` ou lineup `>= 1,0°`, sinon `OK`.
  - `lso.exe grade-ab` convertit les rapports antérieurs au 12 septembre 2026 (sans
    `lineup_deviation_m`, lineup référencé à 75 m) vers la référence 150 m avant de les renoter.

**Table de note CATOBAR** (`project-derived-v7`, `PROJECT-DERIVED`) :

| Résultat | Règle | Points |
|---|---|---:|
| `_OK_` | note `OK` sans aucun épisode glideslope/lineup ni épisode AoA éligible, sans aggravation (`>= 0,075°/s`) ni oscillation (2 inversions de 0,3°) sur les 4 dernières secondes, amplitudes strictes `GS +0,4/-0,3°` et `LU 0,5°`, groove 15-18 s (condition de temps levée pour un straight-in Case III) ; jamais pour un touch-and-go, plafonné à `OK` | 5.0 |
| `OK` | aucun épisode éligible, ou pire épisode lu `OK` dans la table de convention | 4.0 |
| `(OK)` | pire épisode lu `(OK)` dans la table de convention | 3.0 |
| `--` | pire épisode lu `--` dans la table de convention | 2.0 |
| `C` | GS strictement sous `-2,5°` n'importe où dans la trajectoire continue à 463 m ou en dessous (à la gate 1/4 NM sans trajectoire) ; ou sink rate soutenu (>=3 échantillons) `>= 8,0 m/s` ou gîte `>= 30°` à l'intérieur de 463 m | 0.0 |
| `B` | bolter confirmé, finale couverte (`final_coverage`) et aucune des conditions de `C` ; ces conditions priment sur le bolter (`danger_cut_reason`, `src/grading.rs`) : l'issue reste `Bolter`, la note devient `C` | 2.5 |
| `WO` | remise de gaz sans contact dont le LQM DCS ouvre sur `GRADE:WO` (ordonnée par le LSO DCS, `apply_dcs_waveoff_initiator`) | 1.0, aucun si la complétude n'est pas `Complete` |
| `OWO` | remise de gaz sans contact dont le LQM DCS ouvre sur `GRADE:OWO` (décision du pilote) | aucun |
| `WO?` | remise de gaz/go-around dont aucun LQM DCS ne nomme l'initiateur | aucun |
| `WO(P)` | finale reconnaissable sans entrée en groove (`ApproachOnly` sans roll-out) : pattern waveoff, non notée | aucun |
| `NC` | télémétrie insuffisante/invalide ou trap non confirmé | aucun |

**Table de convention** (`convention_effective_severity`, `src/grading.rs`) : note lue pour un
épisode éligible, selon la taille de son pic, la qualité de sa correction et la zone de son pic.

| Taille du pic | Correction | `START`, `MIDDLE` | `IN CLOSE`, `RAMP` |
|---|---|---|---|
| petit (`small`) | bonne | `OK` | `OK` |
| petit | moyenne | `OK` | `(OK)` |
| petit | mauvaise | `(OK)` | `(OK)` |
| moyen (`medium`) | bonne | `OK` | `(OK)` |
| moyen | moyenne | `(OK)` | `(OK)` |
| moyen | mauvaise | `--` | `--` |
| gros (`large`) | bonne | `(OK)` | `--` |
| gros | moyenne ou mauvaise | `--` | `--` |

« Bonne » exige ici `correction = good` **et** le retour de l'axe dans sa bande cible ; un gros
écart vite réduit à un écart moyen puis tenu là se lit sur la ligne « moyenne ». Un petit écart
n'atteint jamais `--`, un écart moyen ne l'atteint que mal corrigé, un gros écart y échappe
seulement s'il est corrigé tôt et bien.

**Ce que `NC` recouvre réellement** — `NC` est un seul symbole d'affichage, jamais une seule raison
interne ; `cause`/`causes` (voir "Contrats de données") distinguent déjà :

| Valeur `cause` | Signification | Catégorie |
|---|---|---|
| `telemetry_gap` | gap dans le segment noté au-delà des limites de gap/extrapolation | Télémétrie trop dégradée pour mesurer |
| `invalid_telemetry` | un sample noté a échoué à la validation (skew, temps non croissant...) | Télémétrie trop dégradée pour mesurer |
| `position_buffer_limit` | buffer de position débordé/perdu dans le segment noté | Télémétrie trop dégradée pour mesurer |
| `insufficient_coverage` | CATOBAR : trajectoire continue arrêtée avant 463 m, ou intervalle de plus de 300 ms / temps non croissant entre deux échantillons (`final_coverage.reason`) | Structurel — rien à noter |
| `insufficient_coverage` (V/STOL) | notation par épisodes privée de points faute d'observation : pas d'entrée en groove, groove non couvert, phase cachée par un trou, contact ou spot non mesuré (`vstol_assessment.cause` donne la raison exacte) | Structurel — rien à noter |
| `insufficient_gates` | CATOBAR sans trajectoire continue : couverture valide/ordonnée incomplète aux gates requises (deux ou trois selon l'éligibilité CATOBAR 3/4 NM) | Structurel — rien à noter |
| `unconfirmed_arrest` | contact observé mais aucun brin DCS/LQM ne confirme un arrêt | Preuve manquante, pas une mesure |
| `unknown` (`Grading::Unknown`) | avion suivi mais jamais devenu une approche notée | Pas un problème de télémétrie du tout |

`cause` est la valeur de plus haute priorité (`Completeness::priority`, `src/track.rs`) ;
`causes.secondary` liste le reste. Un consommateur qui a besoin de cette distinction lit déjà
`cause`/`causes`, jamais le symbole `NC` seul.

CATOBAR conserve les symboles projet (`OK`, `(OK)`, `--`, `C`, `B`, `WO`, `OWO`, `WO?`, `WO(P)`,
`NC`) et `_OK_` automatique (`is_amplitude_perfect`/`grade_from_gates_with_reason_and_policy`/
`compute_catobar_assessment_with_policy`, `src/grading.rs`) : uniquement depuis une passe déjà
`Ok`, sans aucun épisode glideslope/lineup ni épisode AoA éligible, sans aggravation
(`trend_worsening_detail`) ni oscillation (`oscillation_detail`) sur les 4 dernières secondes, si en
plus (1) chaque échantillon continu reste dans `OK_PERFECT_GS_HIGH_DEG`/
`OK_PERFECT_GS_LOW_DEG` (+0,4°/-0,3°) et `OK_PERFECT_LU_ABS_DEG` (0,5°), avec le même pardon
anti-bruit qu'ailleurs (`PERSISTENCE_MIN_CONSECUTIVE_SAMPLES`, 2) — sans trajectoire, chaque porte
comptée, sans pardon — et (2) le temps de groove
(`groove_time_secs`) est connu et tombe dans `15,0..=18,0` s (`OK_PERFECT_GROOVE_TIME_MIN_S`/
`_MAX_S`). Seuil de temps `OFFICIAL` (NAVAIR 00-80T-105 §6.2.4.3, "a 15 - 18 second groove"),
appliqué identiquement à tous les CATOBAR (F-14/F-18/T-45, tous à 3,5° de pente dans
`src/data.rs`), faute de référence de vitesse d'approche par type — limite connue, non résolue.
Bande d'amplitude `PROJECT-DERIVED`, empruntée telle quelle au mod open-source MOOSE `Ops.Airboss`
(`AIRBOSS.GLE`/`AIRBOSS.LUE` `_max`/`_min`), même filiation que `GS_SLIGHT_*`/
`LU_SLIGHT`. Jamais lié au brin (aucun NATOPS ne relie brin et note) ; un touch-and-go plafonne systématiquement un tier sous
`grade_from_gates`, jamais `_OK_`. `lso.exe cadence-ab` ne rejoue pas la détection de toucher, donc
`groove_time_secs` y vaut toujours `None` : `_OK_` n'apparaît jamais dans une note rejouée Case I,
seul l'usage live peut l'émettre ; un straight-in Case III rejoué (`case_iii_straight_in`) peut en
revanche l'atteindre, puisque le temps de groove ne s'y applique pas. Non revalidé en mission live.

Un toucher corrélé prouve un contact, pas un arrêt. `arrest_evidence` retient la première preuve
disponible (`Track::finish()`, `arrest_confirmation_evidence_with`, `src/track.rs`) :

1. `dcs_wire` : `WIRE#` du LQM DCS, de 1 à 4 (toute autre valeur ou format mal formé est rejeté) ;
   confiance `high`, confirmation autoritative (`arrest_confirmation.source = "dcs_lqm"`) ;
2. `hook_transient` : transitoire de crosse complète corrélée à un franchissement de brin (voir
   plus bas) ; confiance `medium` ;
3. `kinematic` : arrêt relatif au bateau brut (`evaluate_deck_arrest_kinematics`, déplacement sur
   1 s) : vitesse `<= 6 m/s` dans les 8 s du contact, tenue sous 8 m/s pendant 2 s sans trou
   `> 300 ms`, entre 60 m avant et 160 m après le point de toucher ; confiance `medium`, ne nomme
   jamais de brin ;
4. sinon `unconfirmed` : cause `UnconfirmedArrest`, aucun point. Avec une crosse lue "up", un
   contact sans arrêt confirmé devient `TouchAndGo`.

`arrest_confirmation.kinematic` est une signature de vitesse distincte, **diagnostique seulement**
(`verdict_effect: "diagnostic_only_no_grading_change"`) : contact corrélé, onset de décélération à
`<= 1,2 s` du contact, vitesse avion-navire `<= 5 m/s` tenue 2,0 s et 3 samples, gaps `<= 300 ms`,
crosse `<= 3 m` au-dessus du pont, sans rebond, départ vers l'avant (`> 10 m/s`) ni issue
contradictoire. Elle ne lève jamais `UnconfirmedArrest`, ne crée aucun brin et n'accorde aucun point.

Câble Rust et DCS restent séparés avec provenance/divergence/confiance ; les surfaces pilote
(Discord, PNG, SQLite/board) n'affichent jamais l'estimation Rust si elle diverge du câble DCS/LQM
affiché — seul le JSON complet garde les deux valeurs pour diagnostic.
`cable_estimated`/`wire_estimated` (grading) est toujours dérivé de `wire_estimation` (JSON),
calculé une seule fois dans `Track::finish()` contre l'historique complet des franchissements.
`wire_estimate_with` essaie trois méthodes, chacune seulement si la précédente ne nomme aucun brin :

1. transitoire de crosse (`hook_deflection_correlated_with_wire_crossing`) : crosse stable
   `>= 0,8` pendant 0,2 s, déviée `<= 0,7` à moins de 2 s de la référence de toucher, revenue sous
   8 s ; le brin est le dernier franchissement survenu au plus 200 ms avant la déviation. Une
   transitoire qui ne nomme aucun brin laisse ses temps dans `wire_estimation` à titre diagnostique ;
2. position d'arrêt (`stop_position_run_out`) : crosse non relevée, arrêt cinématique confirmé et
   type doté d'un run-out (`AirplaneInfo::arresting_run_out_m`, 87 m pour les F-14, absent pour
   F/A-18C et T-45) ; le brin est le franchissement à moins de 6 m de `stop + run_out` ; confiance
   `medium` ;
3. sélection de franchissement (`continuous_hook_plane_crossing`, ou
   `hypothetical_hook_up_plane_crossing` crosse relevée : brin que la crosse aurait accroché, jamais
   un arrêt) : premier franchissement à partir de 1,2 s (`WIRE_ARREST_ONSET_TOLERANCE_S`) avant
   l'onset de décélération, sinon dernier franchissement avant le toucher. La référence de toucher
   doit suivre l'onset (ou ce dernier franchissement, sans onset) de 0 à 300 ms, sinon aucun brin.

L'onset (`observe_horizontal_deceleration`, `wire_estimation.arrest_deceleration_onset_time`) est le
début de 2 échantillons consécutifs à `>= 5,0 m/s²`, `PROJECT-DERIVED`. Il dépend de
`plane.velocity`, que seul le chemin gRPC live remplit : jamais exercé par `lso.exe file`. La
méthode 3 ne rend `high` qu'avec un brin confirmé par DCS et des intervalles `<= 150 ms`. Sa
tolérance de 1,2 s est calibrée sur deux arrêts d'un même pilote et reste non revalidée en mission
live — voir [tasking-roadmap.md](tasking-roadmap.md).

V/STOL reste AV-8B/Tarawa, spot intentionnel 7.5, formule locale expérimentale décrite dans
[VSTOL.md](VSTOL.md). Intended spot, nearest active spot et distance sont séparés. Jamais de note
favorable si incomplet. Le catalogue géométrique actif ne contient que le spot 7.5 calibré ; les
spots 7 et 8 sont des candidats explicites pour le futur, ni actifs ni notés tant qu'aucune
calibration live n'existe pour eux. La vitesse horizontale au premier contact est conservée (`first-contact
horizontal speed`) pour permettre à une future évidence de distinguer VL et RVL sans fabriquer de
seuil aujourd'hui. Un contact suivi d'un départ est normalisé en un go-around/touch-and-go neutre,
jamais en `Bolter` (concept CATOBAR non transposé tel quel). Des contacts dupliqués sont conservés
comme preuve de robustesse plutôt qu'écrasés. Aucune de ces observations ne prouve l'ordre ou la
fiabilité des événements DCS réels côté Tarawa — voir [tasking-roadmap.md](tasking-roadmap.md).

Notation V/STOL par épisodes (`crate::vstol_grading::assess`, politique `vstol-episodes-v6`,
bloc JSON `vstol_assessment`) : **note de production V/STOL** depuis `project-derived-v8`
(décision utilisateur du 21 décembre 2026, prise sans vol humain). `Track::finish()` en prend la
note, les points et la raison (`grade_reason`) ; Discord, le PNG et SQLite les affichent.
`lso.exe grade-ab` la recalcule avec les mêmes entrées (`datums`, bloc `vstol_phases` relu par sa
sérialisation, `spot_distance_m`, issue, LQM). Les points suivent la note, sans bonus de spot :
`_OK_` 5, `OK` 4, `(OK)` 3, `--` 2, `WO` 1, `C` 0, comme l'échelle `OFFICIAL` de NAVAIR
00-80T-111 §16.7 (`_OK_` « OK underline = 5.0 », figure 23-1 « Perfect Pass ») ; tailles,
délais, lectures et seuils sont `PROJECT-DERIVED`. Les tailles et délais écrits plus bas sont les
valeurs compilées ; les tables `[grading.vstol]` les changent (voir "Fichier de réglages"). Quand `vstol_assessment.cause` dit que la passe
n'a pas été assez observée (`VstolAssessment::lacks_coverage` : pas d'entrée en groove, groove
non couvert, phase cachée par un trou, contact ou spot non mesuré, pas de série), la complétude
reçoit `insufficient_coverage` ; une cause de télémétrie y est déjà, une issue (remise de gaz,
issue inconnue) n'en est pas une. Les portes ne décident plus rien en V/STOL. Les notes pilote
(`pilot_notes`, `lso_notation_measured`) écrivent les épisodes du groove V/STOL en notation LSO.

Ancienne note V/STOL des portes (bloc JSON `vstol_gate_grade`, `VstolGateGrade`, politique
`gate-average-plus-spot-bonus-v7`, `verdict_effect = "information_only_former_production_grade"`) :
gardée à côté pour comparaison, lue par rien. Moyenne des trois portes plus le bonus de spot d'une
passe posée (A 1,00, B 0,75, C 0,50, D 0), plafonnés à 5,0, note lue sur ces points (`OK` à partir
de 4,0, `(OK)` de 3,0, `--` de 2,0, sinon `C`), note d'approche `OK` dès 3,5 de moyenne, sans
`_OK_` ; l'initiateur d'une remise de gaz vient du LQM. Valeurs avant tout retrait de points
(télémétrie, issue inconnue). `PROJECT-DERIVED`.

- Groove (`replay_vstol_groove`, `src/track.rs`, sur les `datums`) : mêmes détecteurs purs que
  CATOBAR, roll-out Case I (armement à 600 ft MSL) et straight-in Case III ; la boîte de
  production (3/4 NM, 300 ft) n'y entre pas. Sans entrée ainsi trouvée, la recherche recommence avec
  un dernier virage admis jusqu'à 1 100 ft (`VSTOL_HIGH_LAST_TURN_MAX_ALTITUDE_FT`, altitude maximale
  d'enregistrement ; `entry.last_turn_arm_reason = "port_pattern_turn_above_600_ft"`). Échantillons
  notés, dès l'entrée et quelle que soit l'altitude : valides, inbound, lineup `<=10°` de l'axe
  retenu (point suivant), `x >= 3 m`. Fin au premier échantillon valide sous 3 m du travers du spot
  (`abeam_the_spot`) ou, par l'arrière, à la rampe (`ramp`, lu dans la géométrie, sans phase), ou au
  début du stationnaire, de la translation ou de la descente quand `vstol_phases.approach` se
  termine sur l'une d'elles (`phase_start`) ; la recherche s'arrête là. Un groove qui passe le
  travers est mis de côté et la recherche repart : le dernier groove l'emporte, et un avion qui
  s'éloigne ensuite de plus de 150 m vers l'arrière annule celui qui précède. Un survol du navire
  (l'IA le survole d'abord à 800 ft) ne tient donc jamais lieu de finale (`no_groove_entry`). Un
  échantillon dont l'heure n'avance pas est ignoré. Moins de deux échantillons notés à 500 ft ou
  moins (`VSTOL_GROOVE_CEILING_FT`) : `groove.flown_above_ceiling = true`. Référence (`GrooveSlope::height_error_m`,
  point « Pente » plus bas) : au-dessus de la pente la plus raide, l'écart est la hauteur au-dessus
  d'elle ; entre elle et `min(pente la moins raide, 300 ft)`, aucun écart ; dessous, l'écart à ce
  plancher. Angles par
  `trajectory_deviation_angles_deg`. Moteur `GROOVE_POLICY` = `CONVENTION` sans AoA, sans zone
  `RAMP` (`ramp_distance_m = 0`), sans coupure au toucher physique ; tailles, délais, Cut et
  `_OK_` aux valeurs compilées CATOBAR, dans des constantes séparées, dont seules les tailles sont
  réglables. Couverture (`VstolGrooveReplay::coverage`, mêmes limites que `final_coverage` : 463 m,
  300 ms) : lue sur toutes les captures valides entre le premier et le dernier échantillon noté ; un
  échantillon non noté pour ce que le pilote a volé (hors des 10°, avion qui n'avance plus) n'est pas
  un trou. Les portes ne sont que des mesures. Hors de la zone de production, un `datum` V/STOL est
  gardé au moins toutes les 0,2 s (`VSTOL_PATTERN_DATUM_SPACING_S`), pour que la source à 10 Hz reste
  sous la limite de 300 ms.
- Axe d'approche (`ApproachAxisChoice`, `src/vstol_grading.rs` ; JSON
  `vstol_assessment.approach_axis`) : le lineup du groove se mesure depuis l'axe que l'avion a volé,
  `port_offset` (27,24 m à bâbord de l'axe du navire) ou `tramline` (par l'arrière, droit vers le
  spot : 20,71 m à tribord du premier pour l'origine de l'avion,
  `VstolReference::tramline_starboard_of_port_axis_m`). Les deux approches sont `OFFICIAL` (NAVAIR
  00-80T-111 §6.3, §6.5.2, §6.6) et aucune n'est pénalisée ; ni la nuit ni le cas ordonné ne
  décident, LSO ne sachant pas si le pilote porte des NVG (décision utilisateur du 28 décembre
  2026). Est retenu l'axe dont le pire angle de lineup, calculé comme la note, est le plus petit
  entre 463 et 50 m du travers du spot ; l'axe bâbord l'emporte à égalité ou sans mesure. Au-delà de
  463 m les deux axes se confondent (2,6° d'écart à 1/4 NM, 0,85° à 3/4 NM) ; sous 50 m l'avion peut
  déjà traverser (§6.3 autorise un cross anticipé depuis 45° le jour, 60° la nuit : 21 et 36 m
  derrière le spot). Un échantillon à plus de 10° des deux axes, noté sur aucun, ne compte pas ; s'il
  n'en reste aucun, l'axe bâbord vaut par défaut. Aucune condition de durée : un avion resté entre
  les deux ou décalé tard est noté depuis l'axe le plus proche. Seule exception
  (`settled_by_slope`, `basis = "nearest_slope_neither_axis_held"`) : quand le pire écart est gros
  (3°) depuis les deux axes, soit de 7,9 à 12,9 m de l'axe bâbord, le lineup ne dit plus quelle
  approche a été volée et l'axe retenu est celui dont la pente a été la mieux suivie jusqu'à la
  rampe ; la note reste `--` au mieux avec les valeurs compilées. Ce seuil (`AXIS_NOT_HELD_DEG`) ne
  suit pas les réglages : une tolérance ne change jamais l'axe lu. Le groove entier est noté sur l'axe
  retenu, garde de 10° comprise. Critère et bornes `PROJECT-DERIVED`, essayés sur la seule
  simulation. Les détecteurs d'entrée en groove, les portes, `trajectory_deviations`, `datums` et
  l'ancienne note des portes restent mesurés depuis l'axe bâbord. Seul l'affichage suit l'axe retenu
  (`TrackResult::displayed_gates`, `displayed_trajectory`, `src/track.rs`) : portes, pente et lineup
  recalculés, sur Discord, avec la mention « Over the stern: lineup from the tramline, slope to the
  eye 50 ft above the deck at the ramp », et sur le PNG, avec une note « Axis: tramline (over the
  stern) », notes pilote sans épisode ni commentaire DCS, et les deux vues, dont les guides passent
  alors par le spot 7.5 (dessus) et convergent sur la rampe, puis restent en palier (côté). Rien
  n'est affiché de plus sur l'axe bâbord.
- Pente (`GrooveSlope`, `src/vstol_grading.rs` ; JSON `vstol_assessment.groove.slope`), selon l'axe
  retenu. `port_offset` : 3° vers 120 ft MSL par le travers du spot (§6.3), en Case III comme en
  Case 1. `tramline` : vers l'œil du pilote 50 ft au-dessus du pont à la rampe (§6.5.2.1), sans
  écart lu entre 3,0° et 3,5°. Les sources divergent sur cet angle : 3° dans NAVAIR 00-80T-111
  §6.5.2.1 et dans le manuel du module DCS (§13.5.6), 3,5° pour la ball dans le fichier DCS du
  Tarawa (`GT.OLS`, `CarrierRecovery::Vstol::ols_glide_slope_deg`) ; 12 m les séparent à 3/4 NM,
  3,5 m à 1/4 NM, rien à la rampe. Rampe à 59,29 m derrière le spot (`ramp_astern_of_spot_m`,
  `X_tail` DCS) ; œil à 0,703 m au-dessus de l'origine de l'avion (`AV8B_PILOT_EYE_ABOVE_ORIGIN_M`,
  `src/data.rs`), assiette non connue : à 8° à cabrer il est environ 0,5 m plus haut que lu. La
  bande de 3,0 à 3,5° est un choix `PROJECT-DERIVED`, essayé sur la seule simulation. Que DCS
  calcule la ball depuis l'œil du pilote n'est pas établi.
- Phases (`vstol_phases`), moteur d'épisodes sur les échantillons de chaque phase, erreurs en
  mètres, zones `LEVEL`/`HOVER`/`CROSS` (colonne tôt du barème) et `DESCENT` (colonne tard).
  Décalé à bâbord : stationnaire, hauteur contre 120 ft MSL (3/6/12 m), avant/arrière du travers du spot
  (5/10/20 m), écart à l'axe bâbord (`approach_axis_starboard_of_spot_m`, 5/10/15 m) ;
  translation, hauteur contre 50 ft au-dessus du pont (3/6/12 m), avant/arrière du spot
  (5/10/20 m). Par l'arrière, à leur place : palier (`level_over_deck`), hauteur de l'œil contre
  50 ft au-dessus du pont (3/6/12 m), écart à la tramline (5/10/15 m) ; stationnaire au-dessus du
  spot (`hover_over_spot`), hauteur de l'œil contre 50 ft (3/6/12 m), distance au spot (5/10/15 m).
  Ces tailles sont celles des deux phases remplacées, réglages compris, pour qu'un même écart se lise
  pareil sur les deux approches (`PROJECT-DERIVED`, aucune source chiffrée) : hauteur du palier celle
  de la translation, hauteur du stationnaire celle du stationnaire par le travers, écart à la
  tramline et distance au spot son écart latéral. Descente, sur les deux : distance
  horizontale au point de toucher (2/4/8 m). Palier, stationnaires et translation : délai de correction 5 s, inversion de 1 m, un écart encore là en fin de phase
  n'est pas corrigé ; descente : 3 s, un écart encore là au contact garde sa taille. Un stationnaire
  agité ou tenu loin de sa place est reconnu et noté comme tel (voir « Phases V/STOL ») ; une phase
  qui n'a pas été volée n'est pas notée ; phase absente pour trou de capture, ou phase notée avec un trou de plus de
  300 ms : pas de points.
- Toucher, trois lectures uniques (petit `OK`, moyen `(OK)`, gros `--`) : taux de descente au
  contact (`before_contact`, 2/3/4 m/s), dérive au contact (0,5/1/2 m/s, seulement après une
  descente verticale), distance au spot 7.5 (1/3/5 m). Sans `before_contact` ou sans distance au
  spot, pas de points.
- Note : pire épisode (`grade_from_episode_set`, décalage de zone `LEVEL` 0,3, `HOVER` 0,35,
  `CROSS` 0,4, `DESCENT` 0,45), puis lecture de toucher si elle est au moins aussi mauvaise ; points selon la
  note (`PassGrade::points`), sans bonus de spot. `C` : Cut CATOBAR dans les 463 derniers mètres
  du groove, ou contact à 5,0 m/s ou plus ; jamais pour le stationnaire. `_OK_` : `OK`, posé, aucun
  épisode, toutes les lectures sous leur petite taille, groove dans la bande `_OK_` sans tendance
  ni oscillation ; aucun temps de groove. Touch-and-go : groove seul, plafonné à `OK`.
  `ApproachOnly` : note sans points. Remise de gaz : `WO?`, `WO` ou `OWO` selon le LQM. La
  raison d'un `_OK_` ne cite que les phases reconnues. Finale volée entièrement au-dessus
  de 500 ft (`flown_above_ceiling`) : `--` au mieux, une lecture de toucher aussi mauvaise ou un `C`
  l'emportant sur sa raison ; points selon la couverture, comme les autres. Aucun échantillon
  de groove à moins de 10° de l'axe : `NC`. Cause bloquante : `telemetry_gap`, `invalid_telemetry` ou
  `buffer_limit` de la passe (`TelemetryQuality::vstol_episode_blocking_cause`), jamais
  `insufficient_gates`.

Toucher V/STOL : l'événement DCS `Land`/`RunwayTouch` corrélé (`Track::landed`), admis à 200 m au
plus du spot actif le plus proche (`TOUCHDOWN_MAX_HORIZONTAL_DISTANCE_M`), reste la source
première (`touchdown_basis = "dcs_event"`). Sans lui, un toucher de repli le lit sur le pont
(`VstolRecorder::settled_contact`, `Track::settled_on_deck`), tant qu'aucun toucher n'est établi,
que l'entrée en groove live (300 ft) ait eu lieu ou non, et par-dessus un appel waveoff DCS, comme
un événement ; un avion n'est suivi qu'en vol. Le plan de contact reste à 1 m au plus du pont (dessus ou
dessous), dans une bande de hauteur de 0,2 m, à 18 m au plus de l'axe du pont, pendant 2 s, sans
trou de capture > 300 ms. Le contact est le premier échantillon de cette suite ; une descente
finale à `v` m/s le date jusqu'à `0,2 / v` s trop tôt. DCS laisse un AV-8B de l'IA qui atteint le
pont le traverser (44 à 53 m dessous) puis le remet dessus 6 à 10 s plus tard : quand l'échantillon
qui précède ce repos, sans trou, est à plus de 1 m sous le pont, le contact est le premier
échantillon au niveau du pont ou dessous de la suite continue qui y mène, à 1 m au plus du pont
(`deck_reached_before_fall_through`, `src/vstol_phases.rs`) ; sinon le repos. Un trou de capture
qui cache ce moment laisse le contact au repos. Le même datage vaut pour un événement DCS reçu
pendant la chute, mais dans `vstol_phases` seulement : `touchdown_time_dcs` reste alors l'heure de
l'événement. Le toucher de repli reçoit la même admission à 200 m, la
même issue `Recovered`, la même lecture du spot et les mêmes points qu'un toucher par événement ;
`touchdown_basis` et `cause` valent `settled_on_deck_without_dcs_event`, aucun événement n'est
inventé dans `event_correlation`, et `touchdown_horizontal_speed_mps` reste absent sans vitesse
avion ; position et distance au spot sont celles du contact. Rien d'autre ne fermant alors la
track, elle s'arrête 10 s après le début du repos (`VSTOL_SETTLED_POST_CONTACT_WINDOW_S`). Un
événement DCS arrivé ensuite est un doublon refusé.

Maintien près du pont V/STOL (`VstolRecorder::holding_near_the_deck`,
`Track::vstol_holding_near_the_deck`) : la règle de départ commune (distance au point de toucher
qui regrossit de plus de 150 m, voir « Déclencheur commun touch-and-go/Bolter ») ne s'applique pas
tant que l'avion reste à 60 m au plus au-dessus du pont et à 600 m au
plus du spot, et soit lent (10 m/s au plus par rapport au navire), soit en train de se rapprocher
du spot, à n'importe quelle vitesse ; vitesse et rapprochement sont tirés des positions sur 1 s,
donc aussi en rejeu. Elle vaut avant toute issue (pas de `WO?` pour un stationnaire qui dérive), après
un appel waveoff DCS et après un toucher (pas de touch-and-go pour un avion posé loin du spot).
Les dernières positions (3 s) sont gardées après le toucher pour ce seul usage. Sans échantillon
récent ni vitesse mesurable, la règle de départ s'applique comme avant. Seuils `PROJECT-DERIVED`,
réglés sur l'IA : stationnaire à 15 m au-dessus du pont, 141 m en avant et 73 m à bâbord du spot,
2 à 3,5 m/s, puis dérive jusqu'à environ 420 m du spot à 7 m au-dessus du pont et 1,5 m/s, puis
revient vers le pont à 59 m/s atteints en un seul échantillon, se met en stationnaire au-dessus
du pont et se pose (Tacview serveur des troisième et quatrième essais) ; un avion qui reste
indéfiniment près du pont prolonge la passe.
Positions seules, aucun RPC ajouté ; CATOBAR n'a pas de toucher de repli. La bande, plutôt qu'une
vitesse entre deux échantillons, absorbe les marches de 2 à 14 cm de la hauteur d'un avion posé
dans les positions DCS. Seuils `PROJECT-DERIVED`, réglés sur la capture IA du 21 décembre 2026,
jamais exercés par un pilote humain — voir [tasking-roadmap.md](tasking-roadmap.md).

Lecture d'une passe Case 1 simulée ([src/vstol_simulation.rs](src/vstol_simulation.rs)) : circuit
aux chiffres de NAVAIR 00-80T-111 §6.3 (travers à 0,9 NM et 600 ft, 90 à 425 ft, groove de 1/2 à
3/4 NM volé à 300-350 ft, pente de 3° jusqu'à 120 ft par le travers du spot), virage d'approche
supposé en demi-cercle dans le repère du navire, décélération constante dans le groove.

- La porte 3/4 NM est franchie pendant le virage dès que le roll-out se fait plus près : elle
  porte alors le lineup du virage, 0,2° pour un roll-out à 0,7 NM, 2,0° à 0,6 NM (porte `--`,
  approche `(OK)`) et 6,0° à 0,5 NM.
- Pour un roll-out à 0,4 NM, ce lineup dépasse la garde de 10° : la porte est invalide (l'ancienne
  note des portes ne notait pas la passe ; la notation par épisodes la lit `_OK_` depuis le
  roll-out) ; la raison sérialisée de la porte est
  `outside_approach_lineup`. La recherche de bracket est retentée sur les échantillons suivants
  avec les mêmes échantillons extérieurs, donc un bracket qui ne fait que s'élargir : une
  retentative refusée comme `stale_gate_bracket` ne remplace jamais une raison de refus antérieure
  (`capture_gate_from_window`, commun à CATOBAR ; le statut de la porte, donc la note, ne change
  pas).
- Un groove tenu à 300 ft se lit 0,74° bas à 3/4 NM (porte `(OK)`), contre 0,11° à 350 ft : la
  référence est la droite à 3° vers 120 ft, qui passe à 359 ft à cette distance.
- L'entrée en groove (boîte, plafond 300 ft) se fait vers 0,56 NM, après la porte 3/4 NM.
- `touchdown_horizontal_speed_mps` est une vitesse dans le repère monde : un posé vertical sur un
  navire à 15 kt porte 7,7 m/s. La vitesse relative au navire est dans
  `vstol_phases.touchdown.relative_horizontal_speed_mps`.

Phases V/STOL ([src/vstol_phases.rs](src/vstol_phases.rs), bloc JSON `vstol_phases`, absent en
CATOBAR, `verdict_effect = "phases_graded_by_vstol_episodes"`) : mesures et phases, absentes de
SQLite ; la notation V/STOL par épisodes les note.

- Affichage (`VstolPhaseReport::display_lines`, `terminal_series`, `phase_at`) : une ligne par
  phase, sans symbole de note, dans le champ Discord « V/STOL phases (measured) »
  (coupé à 1 024 caractères) et dans un panneau ajouté sous les deux vues du PNG d'approche
  (`draw_vstol_phases`, `src/draw.rs`). Stationnaire : durée, altitude moyenne contre 120 ft et
  plage, débattements ; translation : durée, hauteur contre 50 ft et plage, dérive ; descente :
  durée, hauteur de départ, taux de descente moyen et maximal, dérives ; par l'arrière, palier et
  stationnaire au-dessus du spot remplacent les deux premières lignes (durée, hauteur de l'œil contre
  50 ft et plage, écart à la tramline ou au spot) ; toucher : lecture
  `before_contact` (taux, dérives, cap relatif) et mention d'un toucher lu sans événement DCS ;
  phase absente : « not identified » et sa raison. Sur le PNG, les quatre lignes partagent la plus
  grande taille de texte, 21 px au plus, à laquelle la plus longue tient dans le panneau
  (`fitting_size`, `src/draw.rs`). Le panneau trace vu de dessus, en mètres et à
  la même échelle sur les deux axes, la série depuis le premier échantillon à 60 m au plus
  au-dessus du pont et 10 m/s au plus par rapport au navire (sans vitesse mesurée : le dernier
  tronçon à 250 m au plus du spot ; par l'arrière, depuis la rampe) jusqu'au toucher, coloré par phase, coupé aux trous de capture
  > 1 s, avec l'axe et les bords du pont (18 m de part et d'autre de l'axe), le spot 7.5, le
  contact et un point au début de chaque phase.

- Série (`VstolRecorder`, appelé par `Track::next_sample`) : de l'entrée en groove au toucher, y
  compris stationnaire, translation, descente et après un `GRADE:WO`. Avant l'entrée en groove (boîte
  de 300 ft), seul un séjour près du pont (60 m au plus au-dessus de lui, 600 m au plus du spot)
  est gardé, et oublié dès que l'avion en sort : une finale restée trop haute a ainsi son
  stationnaire, sa descente et son contact mesurés. Repère des axes du pont,
  origine au spot 7.5 ; la position est celle de la référence que `landed()` compare au spot
  (`AV8B.landing_reference`, avec son décalage latéral), calculée sur la position **brute** du
  navire. `height_above_deck_m` est la hauteur du plan de contact au sol (zéro sur le pont),
  `altitude_msl_m` celle de l'origine de l'avion. `relative_velocity` est la différence des deux
  vitesses fournies par DCS ; la rotation du navire n'en est pas retirée. `trajectory_deviations`
  est inchangée.
- Ni position interpolée ni RPC ajouté : échantillons invalides ou extrapolés (skew > 100 ms)
  écartés et comptés. L'heure de capture décide, pas l'ordre d'arrivée : un échantillon capturé
  avant le toucher mais livré après l'événement est gardé. Vitesse non fournie (rejeu ACMI) :
  absente (`relative_velocity_status`), jamais zéro, et les phases qui en dépendent sont absentes.
- `detect_phases`, après coup et par seuils sérialisés dans `criteria`, tous `PROJECT-DERIVED` et
  réglés sur la seule simulation : `approach` jusqu'à la phase suivante ; `hover_abeam`, vitesse
  relative ≤ 2 m/s pendant ≥ 2 s, 10 à 60 m à bâbord du spot et près du pont (60 m au plus au-dessus
  de lui, 600 m au plus du spot), au plus 30 m en arrière du spot, sans limite propre vers l'avant,
  depuis l'échantillon le plus lent de l'arrivée jusqu'à la translation. Sans deux secondes lentes de
  suite, le stationnaire va du premier ralentissement à la translation s'il dure 2 s
  (`slowed_down_abeam_without_keeping_still`) ; sinon c'est le dernier endroit tenu plus loin à bâbord
  (`held_away_from_the_station`). `cross`, mouvement vers tribord
  > 0,5 m/s qui franchit 10 m à bâbord du spot, à ±30 m de lui, sinon plus en avant si l'avion s'est
  posé, borné par des pauses ≥ 1 s ou par le début de la
  descente ; `vertical_descent`, à moins de 10 m du point de toucher et ≤ 5 m/s, depuis le début de
  l'enfoncement jusqu'au contact ; `touchdown`. Par l'arrière : `level_over_deck`, du dernier
  passage de la rampe à 10 m au plus de la tramline jusqu'au stationnaire ou à la descente, absent
  si aucun des deux ne suit (posé roulé) ; `hover_over_spot`, ≤ 2 m/s pendant ≥ 2 s, depuis le
  premier arrêt au-dessus du pont, même avant le spot (`stopped_over_the_deck`, ≤ 0,5 m/s : une avance
  lente vers le spot reste du palier), jusqu'au début de la descente ; sans arrêt, depuis
  l'échantillon le plus lent à 30 m au plus du spot (`slowest_sample_over_the_spot`) ; arrêté là sans
  tenir, `stopped_without_keeping_still`. Le contact est le premier échantillon posé (≤ 1 m,
  ≤ 0,3 m/s verticalement) tenu jusqu'à l'événement, l'arrivée sur le pont d'un avion qui le
  traverse avant l'événement (`deck_reached_before_falling_through_it`), sinon l'événement ; après
  un toucher de repli, c'est le contact lu sur le pont (`contact_basis` vaut
  `settled_on_deck_without_dcs_event`, ou `deck_reached_before_falling_through_it` après une
  traversée ; `touchdown_source` vaut `settled_on_deck_without_dcs_event`, sinon `dcs_event`).
  Après une traversée suivie d'un repli, l'échantillon d'arrivée sur le pont, qui porte déjà la
  chute, est retiré de la série ;
  `before_contact` donne le taux de descente, la dérive le long et en travers de la tramline et
  le cap relatif de l'échantillon le plus rapide en descente des 0,5 s précédentes.
- Une phase indéterminable, ou contenant un trou de capture > 1 s, est absente et nommée dans
  `absent_phases` avec sa raison. Une translation autorisée avant l'arrêt par le travers n'a pas de
  `hover_abeam` ; un posé roulé n'a que `approach` et `touchdown`. Une passe décalée à bâbord nomme
  `level_over_deck` et `hover_over_spot` absents (`ramp_crossed_away_from_the_tramline`), une passe
  par l'arrière `hover_abeam` et `cross` ; seules les phases de l'approche notée sont affichées.
- `deck_geometry` donne la distance de la rampe au spot et la hauteur de l'œil au-dessus du plan de
  contact.
  `manual_references` porte les 120 ft par le travers et les 50 ft au-dessus du pont de NAVAIR
  00-80T-111 §6.3, et l'œil à 50 ft au-dessus du pont par l'arrière (§6.5.2), pour affichage : ils ne classent rien. Une translation à 120 ft MSL met le plan
  de contact à 48,3 ft du pont.

Référence de toucher AV-8B (`AV8B.landing_reference`, `src/data.rs`) : `(3,43 ; -1,896 ; 0)` dans
le repère avion commun (x tribord, y haut, z avant, celui des crosses CATOBAR), soit 3,43 m à
tribord de l'origine de l'avion, alors que son commentaire vise le poste pilote, 3,43 m vers
l'avant. L'effet sur la distance au spot, et la façon dont le spot 7.5 a été calibré, restent à
vérifier — voir [tasking-roadmap.md](tasking-roadmap.md).

AoA dans `datums`/`pattern_datums` est corrigé du vent une fois une référence de vent établie
(deux appels `AtmosphereService.GetWind` à l'entrée du groove, interpolés par altitude), sinon
retombe sur l'approximation brute (jamais une valeur fabriquée) ; `wind_reference_established`
enregistre lequel des deux cas s'est produit. En CATOBAR, seuls les échantillons issus d'une
référence établie peuvent affecter le grade via les tables avion de `src/data.rs`, sous les
conditions d'éligibilité AoA du grading v7 (voir "Gates, outcomes et câble"). Sans cette
référence, les épisodes restent diagnostiques (`affects_grade=false`) et n'infligent aucune
pénalité. V/STOL n'utilise jamais l'AoA pour sa note.

`GetWind` peut renvoyer de façon intermittente un vecteur vent nul (`180°/0,0 m/s`) : confirmé
provenir du moteur DCS lui-même, pas d'un bug de calcul côté LSO ni du fork (`../DCS-gRPC`,
`src/rpc/atmosphere.rs`, produit fidèlement cette valeur exacte pour un vecteur DCS `(x=0, z=0)`,
hors du contrôle de ce dépôt). Cette sentinelle est mathématiquement indiscernable d'un vrai vent
calme, donc jamais rejetée à l'aveugle : chaque appel `GetWind` (probe basse d'entrée en groove et
requête de fin de tentative) est retenté une seule fois — jamais en boucle — s'il la reproduit
exactement (`query_wind_with_sentinel_retry`, `src/tasks/record_recovery.rs`). Si la probe basse
d'entrée en groove reste suspecte après ce retry, la référence AoA réutilise la valeur de la probe
haute (restée cohérente sur tout le corpus revu) pour les deux points d'interpolation ;
`wind_reference_probes.low` continue toujours d'exposer la lecture brute réellement observée,
jamais falsifiée, et `wind_reference_probes.low_reading_overridden_by_high` signale ce repli. La
requête de fin de tentative retombe sur cette même probe haute si elle est encore suspecte après
son propre retry, avec `wind_reading_is_groove_entry_fallback` pour le signaler dans le JSON ;
sans référence de groove disponible, `wind_heading_deg`/`wind_speed_mps` restent la valeur brute
(même suspecte) plutôt que d'inventer une correction. Repli non validé
en mission live — voir [tasking-roadmap.md](tasking-roadmap.md), P1. Les
tables `aoa_rating` par type (`src/data.rs`) classent la valeur AoA déjà calculée, elles ne la
mesurent pas elles-mêmes. F-14 (toutes variantes, `f14_aoa_rating` : `Fast <= 9,45`,
`SlightlyFast <= 9,95`, `OnSpeed < 10,8`, `SlightlySlow < 11,25°`) et VNAO T-45 (`<= 8,0`,
`<= 8,25`, `< 8,75`, `< 9,0°`) portent des seuils mesurés sur l'indexeur du cockpit (vol de
calibration du 14 septembre 2026, `docs/AOA_CALIBRATION_REVIEW_2026-09-14.md`). Le F/A-18C
(`<= 6,9`, `<= 7,4`, `< 8,8`, `< 9,3°`) garde le bracket indexeur documenté par VRS, sans
vérification en cockpit à ce jour ; les trois types ont `aoa_grading_calibrated = true`.

## Fichier de réglages

[src/config.rs](src/config.rs) lit un fichier TOML optionnel une seule fois au démarrage, avant
l'initialisation du journal : celui de l'option globale `--config <fichier>` (son absence est alors
une erreur), sinon `lso.toml` à côté de `lso.exe`, sinon les valeurs compilées. Aucun rechargement
à chaud. Une clé absente garde sa valeur compilée ; une clé inconnue, un mauvais type, un
`schema_version` autre que 1 ou un `profile` invalide (1 à 64 caractères `[A-Za-z0-9 ._-]`)
arrêtent LSO avec le chemin, la ligne et la cause sur stderr, code de sortie 2.

Réglages lus (`schema_version = 1`) :

| Clé | Défaut | Effet |
|---|---|---|
| `profile` | `default` sans fichier, `unnamed` si le fichier n'en donne pas | nom libre reporté dans les rapports |
| `grading.catobar.corrections.benefit_of_doubt_at_touchdown` | `true` | `true` : un écart encore ouvert quand la série s'arrête (toucher) garde sa taille mesurée (`CorrectionQuality::Average`, `touchdown_ends_correction_assessment`) ; `false` : il compte comme mal corrigé (`CorrectionQuality::Poor`) |
| `grading.catobar.aoa.cap_at_ok_parentheses` | `false` | `true` : un épisode AoA que la table de convention met en bande `--` est ramené en bande `(OK)` (gravité effective −1,0, `aoa_capped_at_ok_parentheses`) ; il n'est jamais ramené à `OK`, et pente, lineup et Cut ne changent pas |
| `grading.catobar.glideslope.small_deg` / `moderate_deg` / `gross_deg` | `0.5` / `1.0` / `2.5` | bandes de taille d'un écart de pente, haut comme bas (`glideslope_sizes`) |
| `grading.catobar.lineup.small_deg` / `moderate_deg` / `gross_deg` | `1.0` / `2.0` / `3.0` | bandes de taille d'un écart latéral, gauche comme droite (`lineup_sizes`) |
| `grading.catobar.aoa.gross_deg` | `2.0` | distance à la bande OnSpeed à partir de laquelle l'AoA est « gros » (`aoa_large_error_deg`) ; petit et moyen restent ceux de `aoa_rating` |
| `grading.catobar.aoa.min_duration_s` | `1.0` | durée minimale d'un épisode AoA pour compter dans la note (`aoa_min_episode_duration_s`) |
| `grading.catobar.aoa.gross_min_duration_s` | `1.0` | durée minimale d'une suite d'échantillons AoA « gros » ; plus courte, elle compte comme moyenne (`aoa_large_min_duration_s`) |
| `grading.catobar.aoa.oscillation_swing_deg` | `1.0` | amplitude minimale d'une inversion AoA (`aoa_oscillation_min_swing_deg`) |
| `grading.catobar.corrections.oscillation_swing_deg` | `0.3` | amplitude minimale d'une inversion de pente ou de lineup, pour la qualité de correction comme pour `_OK_` (`oscillation_min_swing_deg`) |
| `grading.catobar.corrections.deadlines.start_s` / `middle_s` / `in_close_s` / `ramp_s` | `3.0` / `2.5` / `1.5` / `0.75` | délai maximal, depuis le pic et selon sa zone, de la première amélioration durable d'une correction bonne (`correction_deadlines`) |
| `grading.catobar.cut.glideslope_low_deg` / `sink_rate_mps` / `bank_deg` | `2.5` / `8.0` / `30.0` | limites du Cut sous 463 m (`CutLimits`) ; la pente s'écrit en positif |
| `grading.catobar.perfect.glideslope_high_deg` / `glideslope_low_deg` / `lineup_deg` | `0.4` / `0.3` / `0.5` | amplitudes de `_OK_` (`PerfectLimits`) |
| `grading.catobar.perfect.groove_time_min_s` / `groove_time_max_s` | `15.0` / `18.0` | temps de groove de `_OK_`, sans effet sur un straight-in Case III |
| `grading.vstol.glideslope.small_deg` / `moderate_deg` / `gross_deg` | `0.5` / `1.0` / `2.5` | V/STOL : pente du groove, haut comme bas |
| `grading.vstol.lineup.small_deg` / `moderate_deg` / `gross_deg` | `1.0` / `2.0` / `3.0` | V/STOL : écart à l'axe retenu |
| `grading.vstol.hover_height.small_m` / `moderate_m` / `gross_m` | `3` / `6` / `12` | hauteur du stationnaire, et du stationnaire au-dessus du spot par l'arrière |
| `grading.vstol.hover_fore_aft.*_m` | `5` / `10` / `20` | stationnaire en avant ou en arrière du travers du spot |
| `grading.vstol.hover_lateral.*_m` | `5` / `10` / `15` | écart du stationnaire à l'axe bâbord ; par l'arrière, écart à la tramline puis distance au spot |
| `grading.vstol.cross_height.*_m` | `3` / `6` / `12` | hauteur de la translation ; par l'arrière, du palier |
| `grading.vstol.cross_fore_aft.*_m` | `5` / `10` / `20` | translation en avant ou en arrière du spot |
| `grading.vstol.descent_drift.*_m` | `2` / `4` / `8` | dérive de la descente verticale depuis le point de toucher |
| `grading.vstol.touchdown_sink_rate.small_mps` / `moderate_mps` / `gross_mps` | `2` / `3` / `4` | lecture du taux de descente au contact |
| `grading.vstol.touchdown_drift.*_mps` | `0.5` / `1` / `2` | lecture de la dérive au contact |
| `grading.vstol.spot_distance.*_m` | `1` / `3` / `5` | lecture de la distance au spot 7.5 ; la lettre A/B/C/D affichée ne la suit pas |
| `grading.vstol.corrections.hold_deadline_s` / `descent_deadline_s` | `5` / `3` | délai d'une correction bonne en stationnaire, translation et palier, puis en descente |
| `grading.vstol.corrections.oscillation_swing_m` | `1` | amplitude minimale d'une inversion dans ces phases |
| `grading.vstol.cut.touchdown_sink_rate_mps` | `5` | taux de descente au contact à partir duquel le posé est `C` |

Valeurs refusées au démarrage (`CatobarSettings::validate`), après application des défauts : bandes
qui ne respectent pas `0,1 <= small < moderate < gross <= 20`, `aoa.gross_deg` hors de `0,5..=20`, durées AoA hors de
`0..=10 s`, amplitudes d'inversion hors de `0,1..=5°`,
délais qui ne respectent pas `60 >= start >= middle >= in_close >= ramp >= 0`, valeur non finie. Les bandes valent pour la trajectoire continue, pour le repli sur les seules gates
(`legacy_gate_only_grade`) et pour le texte `describe_measured_deviations`. Les limites du Cut et de
`_OK_` sont séparées des bandes. Celles du Cut sont bornées pour pouvoir être déplacées, jamais
désactivées : pente basse `1,5..=4°`, sink rate `6..=12 m/s`, gîte `15..=45°` ; le nombre
d'échantillons (3) et la distance (463 m) restent compilés. Bornes de `_OK_` : amplitudes
`0,1..=1°`, temps `5..=40 s` avec minimum inférieur au maximum.

V/STOL (`VstolSettings::validate`) : bandes en ordre strict, de `0,1` à `20°`, de `0,5` à `50 m` ou de
`0,1` à `20 m/s` ; délais `0..=60 s` ; inversion `0,3..=10 m` ; Cut du posé dur `4..=10 m/s`.

Tout autre seuil reste compilé. `CatobarGradingPolicy::from_settings` (`src/grading.rs`) part de
`CONVENTION` et `VstolGradingPolicy::from_settings` (`src/vstol_grading.rs`) de
`VstolGradingPolicy::COMPILED` ; chacune n'applique que ses propres tables. Restent compilés en
V/STOL : délais de correction, Cut et `_OK_` du groove, choix de l'axe, références de hauteur et de
pente, critères de `vstol_phases`. Le fichier livré
[lso.toml](lso.toml) vaut exactement les valeurs compilées (test dédié). Un binaire qui ne connaît pas
une table du fichier refuse de démarrer : `lso.exe` et `lso.toml` se déploient ensemble.

### Fichier témoin `lso.status.json`

`lso run` (y compris `--positions-only`) écrit `lso.status.json` dans le dossier du fichier de
réglages lu, ou à côté de `lso.exe` sans fichier ([src/status_file.rs](src/status_file.rs)). Aucune
autre commande ne l'écrit. Champs, `schema_version` 1 : `lso_version`, `started_unix_ms`,
`alive_unix_ms`, `heartbeat_interval_s` (10), `stopped_unix_ms` (présent seulement après un arrêt
propre), `config_file_name` (nom sans chemin du fichier que LSO lit au démarrage dans ce dossier,
`lso.toml` par défaut) et `grading_config` (le bloc `EffectiveConfig` des rapports). Une tâche
tokio séparée le réécrit toutes les 10 s, via un temporaire puis un renommage ; `main` y inscrit
l'arrêt après la fin de `run`. Un processus tué ne laisse pas de marque d'arrêt : le lecteur le
tient pour arrêté quand `alive_unix_ms` date de plus de trois intervalles. C'est un état destiné à
être remplacé, pas un artefact de passe : la règle « un artefact existant n'est jamais remplacé »
ne le concerne pas. Un échec d'écriture est journalisé une fois (`warn`) et n'arrête ni ne retarde
rien. LSO ne relit jamais ce fichier. Il ne contient ni chemin, ni UCID, ni nom de pilote.

### Page de réglages

[tools/reglages-lso.html](tools/reglages-lso.html) édite `lso.toml` hors ligne. Le lecteur
TOML 1.1 est intégré (smol-toml, licence BSD à côté du code). Un fichier est validé en entier avant
de remplacer les réglages de la page, les clés absentes prenant les valeurs compilées ; un fichier
refusé laisse la page intacte. La page ne conserve que des valeurs que `CatobarSettings::validate`
et `VstolSettings::validate` acceptent : curseurs et boutons s'arrêtent aux bornes du réglage et à ses voisins ordonnés, avec la
raison affichée sous le champ, et une saisie hors plage reste dans son champ sans être prise, puis
est ramenée à la valeur permise la plus proche quand le champ perd le focus. Dessins, banc d'essai
et aperçu restent ainsi toujours disponibles. Les valeurs compilées (« d'origine ») sont affichées
à côté de chaque réglage et ne se modifient pas depuis la page.

Dans Chrome et Edge (`showDirectoryPicker`), la page se relie au dossier de LSO : elle y lit le
fichier nommé par `config_file_name` du témoin, sinon `lso.toml`, et « Enregistrer » l'écrit en
place. Le premier remplacement d'un fichier que la page n'a pas écrit en garde une copie
`<nom>.bak`. Le dossier relié est mémorisé par le navigateur (IndexedDB). La page relit le dossier
toutes les 4 s et affiche l'un de ces états : modifications non enregistrées, fichier refusé,
enregistré sans témoin, LSO arrêté, LSO utilise ces réglages, ou relancer LSO quand le témoin d'un
LSO en marche porte d'autres valeurs. La comparaison se fait valeur par valeur avec
`grading_config.settings`, jamais par l'empreinte. Un fichier modifié hors de la page est relu si
la page n'a rien de non enregistré. Sans cette fonction du navigateur (Firefox), la page ouvre un
fichier et le télécharge, sans état de LSO. Ouvrir un fichier, relire le dossier, enregistrer ou
tout remettre d'origine s'annule depuis le message qui l'annonce ; le navigateur avertit avant de
fermer une page modifiée.

Les réglages du Harrier ont leurs propres sections (finale, stationnaire, translation, descente et
posé, corrections), dessinées ; le banc d'essai ne les couvre pas, et la page le dit.

Le fichier écrit porte les 62 valeurs effectives (25 CATOBAR, 37 V/STOL) en tables nommées, chaque ligne suivie de sa
valeur d'origine en commentaire (`# origine : 0.5`, avec `· modifié` si elle diffère). La page n'a
pas de champ de nom : `profile` est réécrit tel quel s'il existait dans le fichier lu, sinon omis
(profil `unnamed`). Les autres commentaires du fichier lu ne sont pas réécrits. Les silhouettes
sont des tracés intégrés : F/A-18 d'après le plan trois-vues NASA du F-18 HARV (domaine public),
pont de classe Nimitz d'après « Aircraft carrier comparison.svg » (Wikimedia Commons, CC0), profil
du navire dessiné aux dimensions de la classe. Le logo de l'en-tête, commun à cette page et aux
deux notices ([notation-appontage.html](notation-appontage.html),
[notation-harrier.html](notation-harrier.html)), est l'emblème Albatross de l'Expeditionary
Strike Force fourni par l'utilisateur, intégré en WebP de 168 px (original local :
`.ignore/logo-albatross.png`). La notice CATOBAR dessine ses avions avec les mêmes tracés du F/A-18
(dessus, profil, arrière), recopiés dans ses symboles `jet`, `profile` et `back`. Celle du Harrier a
les siens (`top`, `side`, `back`), tracés d'après deux plans trois-vues du domaine public : YAV-8B de
la NASA pour le dessus et le profil, AV-8B de l'US Navy pour l'arrière.

Les blocs JSON `schema` et `bench-rules` fournissent les données de l'éditeur et du banc d'essai.
Les tests de `src/config.rs` comparent les clés, valeurs compilées, plages indépendantes et ordres
au validateur. Le test de `src/grading.rs` vérifie les cases du barème de convention, les points et
les frontières d'AoA de chaque avion. Celui de `src/status_file.rs` vérifie que la page lit les
champs du témoin. Le banc suppose un appontage Case I complet, un vent connu
et un écart par axe. Le choix « deux zigzags » applique les seuils d'amplitude à un mouvement
simplifié après le pic. La descente et la gîte supposent au moins trois mesures près du pont. Pour
mesurer l'effet sur des trajectoires complètes, utiliser `lso.exe --config <fichier> grade-ab <rapports>`.

`EffectiveConfig` porte `schema_version`, `profile`, `source` (`compiled_defaults`/`file`),
`sha256` et `settings`. `sha256` est le SHA-256 du JSON canonique des réglages effectifs : il ne
dépend ni des commentaires, ni de l'ordre des clés, ni du nom de profil, et change avec toute
valeur effective comme avec l'ajout d'un réglage dans une version ultérieure. La configuration est
installée une fois pour le processus (`config::install`) ;
chaque `Track` en prend une copie partagée dans `Track::new` et la garde jusqu'au rapport.
`lso run` et `lso file` journalisent profil, empreinte, source et fichier au démarrage.

`lso.exe grade-ab` ajoute une colonne `config <profil> (<12 premiers caractères du SHA-256>)` et
un décompte final des notes changées quand la configuration active note autrement que les valeurs
compilées ; sinon sa sortie est inchangée. Les rapports V/STOL forment un second tableau, après
celui des passes CATOBAR : note enregistrée contre notation par épisodes, cause, axe d'approche, entrée et fin du
groove, phases notées et raison décisive. Chaque tableau ne reçoit cette colonne et ce décompte que
si ses propres réglages diffèrent ; en V/STOL, elle donne note, points et raison. `groove-ab` et `cadence-ab`
ne lisent aucun réglage.

Les réglages ont été exercés sur les tests et sur les rapports locaux, jamais en mission live.
Le témoin a été écrit et rafraîchi par un `lso run` réel sans serveur DCS ; la liaison au dossier,
l'enregistrement et les états de la page ont été exercés dans Chrome sans interface, avec le
dossier privé du navigateur à la place du sélecteur de dossier, jamais sur le dossier de
production.

## Événements et complétude

`StreamEvents` est ouvert une seule fois au niveau de la session et partagé avec toutes les tracks.
Une fin propre ou une erreur déclenche une reconnexion exponentielle de 500 ms à 30 s sans arrêter
le collecteur de positions. Le hub conserve les 512 événements les plus récents avec séquence et
temps DCS ; un nouvel abonnement ne rejoue que ceux dont le temps DCS est postérieur au démarrage
de la tentative, puis `EventCorrelator` exige toujours les IDs exacts avion/navire. Après une
fermeture géométrique, une grâce bornée de 2 s récupère dans ce journal un LQM ou contact tardif
avant publication. `event_correlation` expose les nombres de coupures et de reconnexions.

Une panne ou fermeture propre de `StreamEvents` :

- ajoute `event_stream_unavailable` comme diagnostic secondaire ;
- conserve gates et métriques positionnelles ;
- n'appelle jamais `mark_telemetry_gap` ;
- laisse la collecte de positions continuer ;
- expose `event_correlation.stream_status`, détail, preuve antérieure et `outcome_confirmed` ;
- rend confiance/availability insuffisantes si l'outcome dépendant des événements n'est pas
  confirmé ;
- ne retire pas un touchdown/LQM déjà confirmé ;
- ne bloque pas un outcome confirmé indépendamment par les positions, par exemple un bolter.

Les overflows hook/event sont diagnostiques. Seule la perte du buffer positions peut produire
`BufferLimit`.

Pour un LQM matching, le premier événement appartient uniquement à la tentative courante. Un
`GRADE:WO` ou `GRADE:OWO` prouve l'issue waveoff et nomme son initiateur pour la note (`WO`/`OWO`) ;
il arme la clôture de la track sur le départ géométrique. Les LQM ultérieurs ne sont des doublons
que tant que cette même track n'est pas encore fermée, jamais à travers plusieurs circuits.

Une finale avec entrée en groove ou gate significative 1/2-1/4 NM mais sans issue prouvée se termine
en `Grading::ApproachOnly`, jamais en waveoff implicite. En CATOBAR, sans entrée en groove, elle
est notée `WO(P)` (voir "Gates, outcomes et câble"). Sinon, si sa couverture est complète, la note
d'approche reste affichée (`grading_availability = "available_approach_only"`) mais n'accorde aucun
point, en CATOBAR comme en V/STOL (`Track::finish()`, `src/track.rs`) : `grade_points` absent et
`points_eligible = false` dans le JSON, `points_awarded = 0` et `points_eligible = 0` en SQLite
(`grade_points` y vaut le `0` de compatibilité), « (no points) » sur Discord et le PNG. Seule une
passe dont l'issue est connue compte dans une moyenne ; l'issue et la confiance événementielle
restent inconnues. Un touch-and-go garde au contraire les points de sa note d'approche, plafonnée
à `OK`. Une tentative sans groove, gate significative ni événement d'issue conserve
`Grading::Unknown` et n'est publiée sur aucune surface pilote.

## Observabilité runtime

Le mode live (`lso run`) journalise un instantané cumulatif toutes les 10 s (`src/metrics.rs`),
purement observationnel (jamais utilisé pour une décision métier) :

- appels RPC unary et RPC/s, avec latence moyenne/p50/p95/p99/max séparée par catégorie (transform
  avion, transform carrier, autres transforms, hook) et compteurs succès/erreurs/timeouts propres à
  chacune ;
- durée complète de la boucle de recovery et retard de tick Tokio (moyenne/p50/p95/p99/max) ;
- nombre de streams d'événements et de recoveries actifs ;
- `queue_high_watermark` de la file du superviseur (capacité 16) ;
- octets écrits par la publication atomique ACMI/JSON ;
- nombre de rendus PNG et temps de rendu moyen (rendu déporté en `spawn_blocking`, hors boucle
  d'échantillonnage 10-20 Hz).

Les rapports de track ajoutent par-dessus le gap/skew maximum, les compteurs invalid/warning/dropped
et la complétude des buffers bornés.

Journal sur disque : l'option globale `--log-dir <dossier>` ([src/logging.rs](src/logging.rs),
`tracing-appender` 0.2) écrit les mêmes lignes que la console dans un fichier UTF-8 par jour UTC
(`lso.YYYY-MM-DD.log`, rotation au premier écrit après minuit UTC) et supprime les plus anciens
au-delà de `--log-max-files` (défaut 14, élagage aussi à l'ouverture). L'écriture passe par le
thread `non_blocking` de tracing-appender (file de 128 000 lignes, lossy : des lignes sont perdues
plutôt que de bloquer la boucle 10-20 Hz, et le nombre perdu est consigné à la reprise) ; le
`WorkerGuard` est relâché explicitement avant tout `process::exit` pour vider la file. Dossier
non créable ou `--log-max-files 0` : message sur stderr et code de sortie 2 avant toute
initialisation du journal. Le script de lancement local passe ces options.

### Protocole de benchmark

Une optimisation n'est acceptée qu'après une baseline reproductible et seulement si la qualité de
la télémétrie ne régresse pas (voir "Invariants d'optimisation" ci-dessous). Le rejeu hors-ligne
valide la mécanique CPU/RAM/rendu/IO ; RPC, streams, skew et FPS/tick DCS nécessitent le corpus
serveur live.

**Baseline hors-ligne** : builder une fois, puis lancer au moins 20 exécutions propres de la même
fixture depuis un dossier de sortie vide, et relever médiane/p95/max :

```powershell
cargo build --release --locked
$samples = 1..20 | ForEach-Object {
  $process = Start-Process -FilePath .\target\release\lso.exe `
    -ArgumentList @('file','tests\recordings\wire_3_01_T45.zip.acmi') `
    -PassThru -NoNewWindow
  $process.WaitForExit()
  $process.Refresh()
  [pscustomobject]@{
    ExitCode = $process.ExitCode
    CPU_s = $process.TotalProcessorTime.TotalSeconds
    PeakWorkingSet_MB = $process.PeakWorkingSet64 / 1MB
  }
}
$samples | Measure-Object CPU_s,PeakWorkingSet_MB -Average -Minimum -Maximum
```

Consigner aussi octets d'entrée/sortie et temps mur, ainsi que le diff Git exact, la version Rust,
le profil de build, le modèle CPU, la RAM et l'OS avec chaque résultat.

**Matrice live** : rejouer des missions identiques en baseline et en candidat — (1) une recovery
Hornet/CVN, (2) une recovery AV-8B/Tarawa, (3) Hornet/CVN et AV-8B/Tarawa simultanés, (4) 40 joueurs
sur deux navires, (5) cas de stress à trois porte-avions, (6) délai gRPC délibéré, gaps 300 ms/1 s,
reconnect et rotation de mission. Capturer à la résolution de la seconde : CPU/working-set/private
bytes du process, les métriques runtime ci-dessus (RPC/s, nombre de streams), octets disque/s et
high-water marks de file/buffer, percentiles p50/p95/p99 de latence transform/skew/gap, durée de
rendu PNG, et FPS/tick de simulation DCS via l'outil serveur convenu. Au moins dix minutes de
régime stable par run, plus toutes les recoveries ; conserver logs bruts anonymisés et hash de
mission.

**A/B du hook indépendant** : rejouer deux fois la même mission (mêmes hash serveur/mission) :

```powershell
# Candidat : le hook ne peut jamais retarder les transforms
.\lso.exe -v run -o C:\LSO\ab-independent --no-acmi --hook-sampling-hz 4 --hook-timeout-ms 300

# Rollback/contrôle : échantillonnage bloquant
.\lso.exe -v run -o C:\LSO\ab-inline --no-acmi --legacy-inline-hook-sampling
```

Comparer percentiles RPC transform, percentiles de lag boucle/tick, fréquence d'échantillonnage
réelle, source age, gaps et gates valides. `--no-acmi` est volontaire : la disponibilité ACMI ne
fait pas partie de la notation nominale. Le mode indépendant n'est acceptable que s'il préserve ou
améliore la cadence positionnelle sans jamais transformer une observation de hook périmée/inconnue
en certitude.

**Déjà sûr par invariant, pas la peine de re-benchmarker** : la matrice de compatibilité stricte
(paires Cartésiennes invalides exclues) est une correctness requise, pas une réduction de cadence
issue d'un benchmark ; les buffers bornés empêchent une croissance mémoire illimitée ; l'écriture
atomique, l'insertion SQLite idempotente et le rendu en `spawn_blocking` protègent la correction
sous passes concurrentes. Tout travail supplémentaire de cache de transform, déduplication RPC ou
allocation reste conditionné à une mesure live — voir les invariants ci-dessous.

**Aucune preuve n'existe encore** pour la charge 40 joueurs/trois porte-avions ni pour l'impact sur
le FPS/tick de simulation DCS : ne jamais l'affirmer sans une mesure live nouvelle (voir "Règles de
vérité").

### Protocole de capture de preuve live

Pour qu'une session live compte comme preuve (et pas seulement comme test manuel) : un dossier par
test, nommé heure UTC + ID de scénario, contenant build/versions DCS et hash de mission, SHA-256 du
DLL déployé et de chaque fichier Lua DCS-gRPC, log DCS, log DCS-gRPC, trace LSO, JSON, ACMI optionnel
et log de l'observateur d'événements indépendant, début/fin UTC synchronisés plus session/génération
DCS, IDs d'unité avion/carrier et jeton pilote anonymisé (**jamais l'UCID**), et les actions de
scénario attendues écrites **avant** de regarder les résultats. Une correspondance jeton↔participant
ne doit être conservée que si nécessaire, jamais partagée ; aucun UCID dans fixtures, documentation,
PNG, ACMI ou tickets.

Une preuve live n'est suffisante que si des runs répétés s'accordent et que les versions/hash
capturés sont identiques d'un run à l'autre. Ne promouvoir en fixture déterministe anonymisée
qu'à cette condition, en consignant explicitement ce que la preuve démontre et ce qu'elle ne
démontre pas. Un test de robustesse logiciel (absence/duplication/délai/réordonnancement simulés)
reste une simulation conservative, jamais une preuve de comportement DCS réel.

### Invariants d'optimisation (à respecter avant toute promotion de performance)

Une optimisation n'est acceptable que si elle ne dégrade, sur aucun scénario testé, aucun des
éléments suivants : échantillons manquants/invalides/périmés, skew/gap maximum ou p95, erreurs de
corrélation ou sorties dupliquées, interaction entre recoveries, débordement de file, redémarrages
de tâche de recovery. La cadence active 10-20 Hz de la zone de notation est fixe ; un remplacement
de la découverte/pré-filtrage par `StreamUnits` (côté fork) n'est acceptable qu'après une expérience
mesurée, jamais par défaut. Un éventuel cache de transform partagé devrait être indexé par unité,
imposer sa propre fraîcheur, et ne jamais réutiliser une donnée à travers une coupure de session/
génération ou de RPC.

## Respawns et isolation

Le registre stocke session, génération, IDs et noms. Un avion ou carrier de même nom avec nouvel ID
annule toutes les tâches de l'ancienne incarnation dans la même session/génération. Les autres
unités et générations restent isolées. Les guards prioritaires sont relâchés à l'abort. La
suspension des détecteurs reste limitée au même avion (JSON : `detector_suspension_scope:
same_aircraft`), donc une autre recovery simultanée peut être découverte.

Clé de corrélation d'une recovery (supervision/registre, distincte du `recovery_id` de nommage de
fichier plus bas) : `session + génération + ID unité avion + identité interne pilote + ID unité
carrier + mode de recovery`. Identité interne : humain résolu = UCID du slot réseau occupé (jamais
le nom d'affichage) ; humain non résolu = clé locale session/unité ; IA = `ai:<session>:<unit_id>`
(`src/commands/run.rs`). Ces clés privées ne sont jamais journalisées ni placées dans un artefact
public.

Matrice de compatibilité stricte (paire sans entrée = aucun détecteur créé) : AV-8B NA + LHA Tarawa
= V/STOL ; avion à crosse supporté + géométrie Nimitz/Forrestal = arrêté ; AV-8B NA + porte-avions
arrêté, ou avion à crosse + Tarawa = incompatible. Découverte initiale et événements `Birth`
ultérieurs utilisent la même matrice, quel que soit l'ordre d'apparition avion/navire.

## Mode `--positions-only`

Conserve seulement le collecteur et le JSON diagnostic :

- aucune lecture/validation de `--discord-users`, webhook forcé à `None` ;
- pas de SQLite, dashboard, session board ou Discord ;
- pas de hook, canal hook ou client legacy ;
- pas de stream d'événements recovery ni métrique de stream correspondante ;
- pas de writer/metadata/unit RPC ACMI ;
- pas de World/theatre ni mission-time output-only ;
- pas de PNG/rendu ;
- JSON, provenance, cadence, gaps, source age, skew et latences positions conservés.

Le stream superviseur Birth/session reste nécessaire à la découverte et l'isolation des unités.

## Persistance et atomicité

`recovery_id = s<session>-g<generation>-p<plane>-c<carrier>-t<dcs_ms>`.

- Nom de fichier de base réellement écrit sur disque (`src/tasks/record_recovery.rs`) :
  `LSO-<horodatage wall-clock>-<nom pilote assaini ou "unknown">-<...>`, distinct du `recovery_id`
  logique ci-dessus — évite toute collision entre deux passes simultanées y compris à l'affichage.
- Aucun `try_exists + rename`.
- Écriture dans un temporaire du même dossier, flush + `sync_all`, puis `hard_link(temp,
  destination)`.
- Création atomique sans remplacement sur Windows et Unix.
- Temporaires et répertoires de rendu nettoyés.
- Claim process-scoped `(out_dir, recovery_id)` contre deux noms concurrents.
- Le JSON identifie le producteur gagnant ; seul lui poursuit ACMI, SQLite, rendu, session log et
  Discord.
- Un artefact existant n'est jamais remplacé.

Capacités des buffers bornés en mémoire (`src/track.rs`, `src/tasks/event_hub.rs`) :
`datums`/`pattern_datums` et ancres
valides séquence/tick/temps utilisées pour la couverture, 72 000
échantillons chacun (`MAX_TRACK_SAMPLES`), `trajectory_deviations` 4 000 (`MAX_TRAJECTORY_SAMPLES`),
preuves d'événements 256 (`MAX_EVENT_EVIDENCE`), timeline d'observations source invalides 512,
observations de hook 2 048 (`MAX_HOOK_EVIDENCE`, ~8,5 min à 4 Hz), série `vstol_phases` 12 000
(`MAX_VSTOL_SAMPLES`, 10 min à 20 Hz, les plus anciens évincés et comptés) ; file du superviseur 16
(`queue_high_watermark`, voir "Observabilité runtime") ; journal événementiel de session 512. Les
timelines hook/source-invalide sont des
rings/diagnostics explicites avec booléen et compteur de troncature ; le hook évince le plus ancien
afin de préserver prioritairement le dernier quart de nautique et le contact. Leur dépassement ne
modifie pas la complétude positionnelle. Seule une perte/débordement de positions dans le segment
noté produit `BufferLimit`.

SQLite : migrations additives 2–11 (`schema_migrations`), index unique partiel `recovery_id`,
`INSERT OR IGNORE`, base ouverte en mode WAL avec `busy_timeout` 2 s pour qu'un lecteur externe
(page LSO du DCS Web Dashboard, qui ouvre `lso.db` directement) puisse interroger le board pendant
une insertion. Discord seulement pour une nouvelle ligne. UCID uniquement SQLite, jamais
JSON/PNG/ACMI/Discord/log public. `--web-port` et `--web-expose-ucid` ne sont
reconnus que pour arrêter LSO avec un message explicite.

Contenu des migrations (`src/db.rs`) : 1 = table `passes` ; 2 = champs
recovery/session/carrier/complétude/provenance du brin + index unique de recovery ; 3 =
`points_awarded` (sépare un vrai zéro d'une absence de points) ; 4 = spot visé, spot actif le plus
proche et distance au spot visé, séparés ; 5 = gap du segment noté, santé télémétrie, confiance de
l'estimation de brin et disponibilité de la note ; 6 = causes secondaires encodées JSON (`cause`
legacy reste la colonne primaire) ; 7 = `arrest_evidence` (`dcs_wire`, `hook_transient`,
`kinematic`, `unconfirmed`, `none`) et `hook_state` commandé (`up`/`down`/`unknown`) ; 8 =
`lso_notation`, `lso_notes` et `lso_notes_source` (`dcs`/`measured`), écrits par le même calcul
`pilot_notes` (`src/tasks/record_recovery.rs`) que l'embed Discord : commentaire DCS et sa
traduction, ou à défaut notation mesurée par LSO (`from_episodes`, puis résumé des gates). La page
LSO du DCS Web Dashboard affiche ces colonnes telles quelles et ne retraduit `dcs_grading` que pour
les lignes antérieures ; 9 = `ordered_case` (`I`/`II`/`III`/`indeterminate`, règle ED),
`natops_case` (diagnostic), `night` (fenêtre NATOPS, 0/1) et `flown_approach`
(`overhead_pattern`/`straight_in`/`unknown`), NULL pour les lignes antérieures ; 10 = `grading_profile` et `grading_config_sha256` (profil et empreinte de la
configuration qui a noté la passe, voir "Fichier de réglages"), NULL pour les lignes antérieures ;
11 = `grade_reason`, le texte « Why This Grade » de l'embed Discord, écrit par le même calcul
(`why_this_grade`, `src/tasks/record_recovery.rs`), NULL pour les lignes antérieures. `lso_notes` ne
décrit que l'approche ; en V/STOL, c'est souvent le posé qui décide.
Au démarrage, chaque `ALTER TABLE` est précédé d'une inspection
`PRAGMA table_info(passes)` ; une erreur de migration inattendue est retournée, jamais avalée comme
une simple "colonne déjà existante". Les lignes existantes sont préservées. `points_awarded` vaut
`true` par défaut pour les lignes historiques (une note numérique existait toujours avant ce champ)
; une nouvelle ligne incomplète stocke `0` dans la colonne legacy non-nullable `grade_points` (pour
compatibilité SQL) mais `points_awarded = false` — l'API sérialise ce dernier champ, jamais un zéro
fabriqué à partir de `grade_points` seul.

Avant tout futur changement de schéma ou nettoyage destructeur : conserver des fixtures de la base
et du JSON les plus anciens réellement rencontrés en production, et tester la migration forward et
l'affichage dashboard dessus avant de merger.

## Provenance Git et baseline

`build.rs` injecte commit et dirty. Dirty = `git status --porcelain=v1 --untracked-files=no` :
modifications/suppressions/staging suivis participent ; fichiers non suivis et `target/` ne
participent pas. Tous les chemins suivis, index, HEAD et ref active déclenchent Cargo ; `build.rs`
et `build_support.rs` ont des triggers explicites. `tests/build_provenance.rs` teste la logique
déterministe.

`--baseline-manifest` refuse objet vide, clés inconnues, valeurs vides et SHA-256 mal formés. Les
erreurs affichent chemin, ligne, colonne et cause système. Manifeste typé optionnel fourni par
l'opérateur : build DCS, versions mission/module, et SHA-256 de la mission et du DLL/Lua DCS-gRPC
déployé. Une valeur inconnue reste absente plutôt que déduite.

## Diagnostics d'erreur

[src/error.rs](src/error.rs) préserve `source` et affiche message système IO, chemin
contextualisé, ligne/colonne JSON, détail SQLite, rendu, ACMI et Discord. Le point de terminaison
journalise display et chaîne debug. Les échecs SQLite/PNG/ACMI/Discord arrivent après
`Track::finish` et ne modifient jamais rétroactivement les preuves positionnelles.

## Contrats de données

JSON porte `schema_version: 9`, évolution additive : aucun champ n'est supprimé ni renommé.

- `cause` est l'alias primaire ; `causes` contient primaire/secondaires ; diagnostic possible
  `event_stream_unavailable`. `grading_availability` vaut `available`, `available_approach_only`,
  `unavailable_event_outcome` ou `unavailable_technical`.
- `event_correlation` : état du stream, `outcome_confirmed`, `unavailability_count`/
  `reconnection_count`.
- `trajectory_deviations[]` porte `lineup_deviation_m`/`alt_m`/`bank_deg`/`sink_rate_mps` et
  `track_angle_deg` (route sol, non notée), `datums[]` porte `roll_deg` : contexte, sauf
  `bank_deg`/`sink_rate_mps` qui alimentent le Cut dédié.
- `final_coverage` (CATOBAR seulement) : `covered`, `basis` (`continuous_trajectory`/`gates`),
  `reason`, distance du premier et du plus proche échantillon, plus long intervalle entre deux
  échantillons et sa distance ; voir "Gates, outcomes et câble". Nouvelle valeur de `cause` :
  `insufficient_coverage`, aussi écrite telle quelle dans la colonne SQLite `cause`.
- `groove_time_secs` : donnée utilisée pour `_OK_` automatique. `groove_entry` : preuve d'entrée en
  groove. `gate_deviations.*_quality` : bornes source du bracket et `coverage_source`.
- `wind_heading_deg`/`wind_speed_mps`, `wind_reference_established` et `wind_reference_probes`
  (réponses brutes `GetWind`, absent sans référence de vent), purement diagnostiques.
  `wind_reference_probes.low_reading_overridden_by_high` et `wind_reading_is_groove_entry_fallback`
  (toujours présent) signalent le repli sur la probe haute face à la sentinelle `180°/0,0 m/s`.
- `telemetry_quality` : `capture_gap_*`, `delivery_age_*`, continuité lecteur et
  `invalid_source_observations` (attribution, base de bornage, intervalle couvert, effet sur le
  verdict).
- `hook_observation` : timeline et troncature ; `hook_state` : état de crosse commandé.
- `arrest_evidence`, `arrest_confirmation` (dont `deck_kinematics` : `confirmed`, `reason`,
  référence de contact, début et durée du maintien, vitesse relative minimale, `x` au
  ralentissement) et `wire_estimation` (`reason`, franchissements `finite_hook_plane_crossing`,
  `hook_deflection_time_dcs`/`hook_recovered_time_dcs`/`correlation_lag_ms`,
  `arrest_deceleration_onset_time` absent sans décélération soutenue). Sans brin DCS, `cause` peut
  valoir `hook_transient_arrest_without_dcs_wire` ou `kinematic_arrest_without_wire`.
- `pattern_rendering` : nombre de branches de circuit, index primaire compté à partir de zéro, motif
  de sélection et nombre de branches atténuées ; décrit le rendu, jamais le grading.
- `touchdown_basis` (V/STOL seulement, absent sans toucher) : `dcs_event` ou
  `settled_on_deck_without_dcs_event` ; `cause` vaut alors `correlated_touchdown` ou
  `settled_on_deck_without_dcs_event`.
- `vstol_phases` (V/STOL seulement) : `verdict_effect`, `criteria` (dont `settled_*`,
  `deck_max_lateral_from_centerline_m`, `holding_*`, `level_*` et `spot_hover_*`), `deck_geometry`,
  `manual_references`,
  `relative_velocity_status`, `touchdown_source`, `deck_fall_through` (instant d'arrivée sur le
  pont, hauteur la plus basse, instant de remise sur le pont absent si un événement est venu
  avant ; absent sans traversée), les phases présentes (`approach`, `hover_abeam`, `cross`,
  `level_over_deck`, `hover_over_spot`, `vertical_descent`, `touchdown` ; `approach.end_basis` peut
  valoir `level_start` ou `spot_hover_start`), `absent_phases`,
  puis `series` et ses compteurs (`series_truncated_samples`, `series_skipped_*`,
  `series_max_skew_ms`) ; environ 0,5 Mo pour une minute de série à 20 Hz.
- `vstol_assessment` (V/STOL seulement, note de production) : `policy`, `verdict_effect`
  (`production_grade`), `grade`, `points`, `points_eligible`, `reason`,
  `cause` (`graded`, ou ce qui retire les points), `approach_axis` (absent sans entrée en groove :
  `axis` = `port_offset`/`tramline`, `basis` = `smallest_worst_lineup`,
  `nearest_slope_neither_axis_held` (avec le pire écart à chaque pente, `worst_slope_from_port_deg`
  et `worst_slope_from_over_the_stern_deg`) ou `port_by_default_nothing_measured_there`, `reason` en clair, `judged_from_m`, `judged_to_m`,
  `sample_count`, pire lineup signé depuis chaque axe, `tramline_starboard_of_port_axis_m` à
  retrancher pour relire portes, `trajectory_deviations` et `datums` depuis la tramline), `groove` (`entry`, `end_time_dcs`,
  `end_basis` = `abeam_the_spot`/`ramp`/`phase_start`, `sample_count`, `coverage`, `floor_ft`,
  `ceiling_ft`, `flown_above_ceiling`,
  `slope` : référence, pied de la pente, angles le moins et le plus raide), `graded_phases`, `episodes`,
  `touchdown_readings` (mesure, valeur, unité, taille et ses trois bornes) et `cut_reason`.
- `vstol_gate_grade` (V/STOL seulement, comparaison) : `policy`, `verdict_effect`,
  `approach_grade`, `approach_points`, `spot_bonus_points`, `grade`, `points`. Depuis v8, le champ
  racine `spot_bonus_points` est absent : le bonus n'entre plus dans les points.

Voir "Gates, outcomes et câble" et "Contrat de
télémétrie" ci-dessus.

Le bloc `recovery_case` (absent en `--positions-only`) porte
`ordered`, `natops_case`, `night`, `source` (`groove_entry`/`attempt_start`/`none`), les deux
évaluations complètes `at_attempt_start`/`at_groove_entry` (règle, raisons, entrées inconnues,
diagnostic NATOPS et ses `night_readings`, hypothèses, conditions dérivées), `flown_approach`,
`mismatch` et
`diagnostics`. Il n'est lu par aucune règle de notation.

Le bloc `grading_config` (toujours présent) porte `schema_version`,
`profile`, `source`, `sha256` et `settings` (l'arbre complet des réglages effectifs, défauts
compris) : la configuration avec laquelle la passe a été notée. Son absence désigne un rapport
antérieur, noté avec les valeurs compilées de son binaire.

`grading_episodes` porte, pour chaque épisode, l'axe, les temps/durée, la zone et son poids, les
gravités brute/corrigée/effective, le pic (instant, zone, valeur brute, erreur normalisée et
direction/classe), les délais vers l'amélioration durable et AUCUN, le niveau et le nombre de
samples stabilisés, l'aggravation postérieure, les inversions, la qualité et la justification
déterministe de correction, `affects_grade` et le diagnostic éventuel d'AoA non fiable.
Le tableau est vide pour V/STOL (ses épisodes sont dans `vstol_assessment`). `dcs_grading_parsed` porte la
lecture typée du commentaire DCS contre le glossaire NATOPS (`src/lso_notation.rs` :
`grade`, `wire`, `deviations[]{symbols, magnitude, suffix, waveoff}`, `ball_call`, `free_text`,
`unknown[]`) et `lso_notation_measured` les épisodes ayant compté pour la note écrits dans la
même notation ; les deux sont absents quand il n'y a rien à écrire.

SQLite utilise le vocabulaire snake_case du JSON. L'absence d'un champ signifie
legacy/unknown, jamais favorable. `points_awarded` (`src/db.rs`, booléen) distingue explicitement
"aucun point attribué" (outcome non éligible) d'un vrai zéro de points — ne pas confondre les deux
côté API/dashboard.

## Build

Prérequis : toolchain Rust stable (édition 2021, pas de `rust-toolchain.toml` figé) et un accès
réseau à GitHub au premier build — `Cargo.toml` résout `dcs-grpc-stubs` via un pin Git sur le tag
`v0.10.0` du fork `sevenfifty777/rust-server` (voir "DCS-gRPC et dépendances" plus haut). Aucun
checkout frère n'est nécessaire.

- Build direct : `cargo build --release` (ou sans `--release` pour un binaire debug non optimisé)
  depuis la racine du dépôt ; produit `target/release/lso.exe` (ou `target/debug/lso.exe`).
- Script Windows fourni, [build.ps1](build.ps1) (non suivi par git, local) :
  `./build.ps1` (release par défaut) ou `./build.ps1 -Configuration debug` — exécute
  `cargo build --locked` (+ `--release` sauf en debug) et affiche le chemin du binaire produit en
  cas de succès ; utile pour toujours builder avec `Cargo.lock` figé (`--locked`) sans y penser.
- Vérification complète avant commit (celle que la CI exécute, voir plus bas) :
  `cargo test --locked --no-fail-fast`, `cargo fmt --check`, `cargo clippy --locked --all-targets
  -- -D warnings`, puis `git diff --check` (espaces/fins de ligne en conflit).
- Lancer le binaire construit : voir [README.md](README.md), "Quick start", pour les options CLI
  (`lso run -o <dossier>`, variable `DCS_GRPC_API_KEY`, etc.) — non dupliqué ici.
- Rejeu hors-ligne d'un ACMI déjà produit par LSO (pas un fichier Tacview quelconque) :
  `lso.exe file <chemin.zip.acmi>`, ex. `lso.exe file tests\recordings\wire_3_01_T45.zip.acmi`
  (fixtures de test réellement présentes dans `tests/recordings/`). Les quatorze passes réelles de
  `tests/recordings/live_2026-09/` (T-45, F-14B(U), 2–3 septembre 2026) ont chacune un sidecar
  `*.hook.json` (timeline du draw argument de crosse, crosse commandée par le pilote, `WIRE#`
  DCS comme étiquette) que `src/tests.rs` rejoue trois fois : telle quelle, sans le message LSO
  DCS (`ReplayOptions::ignore_dcs_grading`), puis sans aucune donnée de crosse. Le rejeu lit la
  propriété ACMI `LSOHook` quand elle existe, continue 10 s après le toucher et redémarre une
  track après une tentative close sans toucher ni recovery déjà établie (`Track::is_recovered` :
  arrêt sans événement, toucher V/STOL de repli). Il ne peut pas reproduire le timing réseau,
  l'UCID, la livraison d'événements DCS ni la performance serveur, et ne porte pas de vitesse
  (`plane.velocity`) : la signature `arrest_confirmation.kinematic` y est toujours vide.
- Comparaison Case I roll-out sur un rapport ou dossier JSON v3 : `lso.exe groove-ab <chemin>`.
  Sortie TSV sur stdout avec anciennes/nouvelles entrée et durée, diagnostics au nouvel instant et
  amplitudes ajoutées avant l'ancienne entrée ; entrées jamais modifiées. La note
  `new_geometric_grade` est la note géométrique avant application des causes techniques/
  événementielles du rapport original. En V/STOL, seule la colonne `flown_approach` est renseignée
  par le rejeu, depuis le groove noté.

## Déploiement et rollback

Runbook opérationnel (jamais exécuté en conditions réelles chronométrées à ce jour — voir
[tasking-roadmap.md](tasking-roadmap.md)). La phase 1 ne déploie ni ne modifie DCS-gRPC, le
protobuf, le DLL ou le Lua.

**Préparer un candidat** : exécuter les vérifications obligatoires (voir "Build"), builder avec
`cargo build --release --locked`, noter le SHA-256 de `lso.exe` et la révision/diff Git, copier le
candidat dans un dossier versionné sans jamais écraser le binaire actif, sauvegarder `lso.db`
(sauvegarde SQLite ou copie fichier process arrêté), conserver le binaire précédent et sa
configuration à côté du candidat. Layout suggéré :

```text
C:\LSO\releases\<revision>\lso.exe
C:\LSO\releases\previous\lso.exe
C:\LSO\data\lso.db
C:\LSO\active.txt
```

Le dossier de sortie reste partagé car les migrations sont additives — mais tester l'ancien binaire
contre une copie de la base migrée avant tout changement en production ; s'il ne sait pas lire les
colonnes additives, le pointer vers la sauvegarde pré-changement lors d'un rollback.

**Bascule** : arrêter uniquement le process/service LSO et attendre sa sortie, mettre à jour le
chemin de l'exécutable ou le pointeur de version, démarrer et vérifier sous deux minutes : connexion,
version/session serveur rapportée, aucune erreur de migration, nombre de paires strictes attendu,
page LSO du DCS Web Dashboard qui lit bien `lso.db`, log de métriques à 10 s. Rollback immédiat d'acquisition de position sans
changer de binaire : redémarrer avec `--position-source unary` ; `--legacy-inline-hook-sampling`
restaure indépendamment l'ancien chemin hook bloquant. Conserver les logs bufferisé et indépendant
avant la bascule pour garder les percentiles A/B comparables. Le candidat bufferisé exige le
DLL/Lua/protobuf DCS-gRPC exactement de la même ligne d'API que celle validée à l'exécution (voir
"DCS-gRPC et dépendances", `dcs_grpc_compatibility`) — ne jamais mélanger avec un DLL/Lua d'une autre
ligne, ni déployer seulement une moitié du paquet serveur.

**Rollback en moins de cinq minutes** : arrêter LSO, pointer vers le binaire précédent préservé, si
un test de compatibilité l'a exigé écarter la base de la tentative ratée et restaurer la sauvegarde
pré-changement (sans jamais écraser la copie ratée avant diagnostic), redémarrer l'ancien binaire,
confirmer connexion gRPC/session ID/dossier de sortie/lecture de `lso.db` par le dashboard, consigner heures UTC,
hashs de binaire et raison. Un rollback réussi se mesure à la reprise de l'enregistrement local ;
un échec Discord/PNG est secondaire et ne doit jamais retarder la restauration de la persistance
locale.

Non validé à ce jour : cette procédure n'a jamais été chronométrée sur une copie de
staging avec le vrai wrapper de service et les permissions filesystème réelles — un runbook écrit
seul ne valide pas l'objectif des cinq minutes.

## CI et sécurité

`.github/workflows/ci.yml` exécute build/test avec `--locked`, Clippy `--locked --all-targets --
-D warnings`, rustfmt, installation épinglée de `cargo-audit 0.22.2 --locked`, puis `cargo audit`.
Ne jamais modifier silencieusement `.cargo/audit.toml`.

## Fichiers de contexte associés

- [primer.md](primer.md) : explication human-first, vulgarisée, du fonctionnement complet du
  module (DCS / DCS-gRPC / DCS-gRPC-lso, les 8 étapes d'un appontage noté), et de la logique de
  notation en détail vulgarisé.
- [tasking-roadmap.md](tasking-roadmap.md) : roadmap technique, décisions ouvertes et bugs connus
  non résolus ou non revalidés — voir "Règles de maintenance des documents markdown racine"
  ci-dessus.
- [CHANGES.md](CHANGES.md) : historique changelog synthétique de toutes les versions.
- [README.md](README.md) : usage utilisateur (installation, options CLI).
- [VSTOL.md](VSTOL.md) : spécification V/STOL AV-8B/Tarawa.
- [notation-appontage.html](notation-appontage.html) : notice pilote illustrée de la notation
  CATOBAR (un seul fichier hors ligne, en français) : parcours de la détection à la note, zones,
  tailles d'écart, AoA par avion, Cut, épisodes, barème de convention, `_OK_` et six passes
  commentées, avec les valeurs compilées. À relire, comme [primer.md](primer.md), après tout
  changement de règle ou de valeur compilée observable par un pilote ; elle ne nomme ni
  `lso.toml` ni ses réglages.
- [notation-harrier.html](notation-harrier.html) : notice pilote illustrée de la notation V/STOL
  (AV-8B sur Tarawa, même présentation, un seul fichier hors ligne, en français), marquée « Valeurs
  provisoires » : les deux chemins, la finale, les quatre dangers, le stationnaire, la translation et
  le palier, la descente et le contact, le barème avec un essai interactif, six passes dont la note
  est celle que `vstol_assessment` donne sur la simulation, et ce qui reste à vérifier en vol. Mêmes
  règles de relecture que la notice CATOBAR ; ses valeurs sont écrites dans la page, sans test qui les
  compare aux valeurs compilées.

Dans `docs/` : [docs/ADMIN_GUIDE.md](docs/ADMIN_GUIDE.md) (administration),
[docs/RUN_OPTIONS_NORMAL_AND_TEST.md](docs/RUN_OPTIONS_NORMAL_AND_TEST.md) (options de lancement),
[docs/GRADING_REFERENCE.md](docs/GRADING_REFERENCE.md) et
[docs/HOW_GRADING_WORKS_PLAIN_LANGUAGE.md](docs/HOW_GRADING_WORKS_PLAIN_LANGUAGE.md) (notation),
[docs/LSO_SHORTHAND_GLOSSARY.md](docs/LSO_SHORTHAND_GLOSSARY.md) (notation LSO). Les documents dont
le nom porte une date sont des revues, plans ou prototypes valables à cette date.
