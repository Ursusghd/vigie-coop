# VIGIE-Coop - ordre de presentation et script de pitch

Ce document sert de fil conducteur pour presenter VIGIE-Coop devant un jury,
un partenaire metier ou une structure financiere. L'objectif n'est pas de
reciter toute la documentation technique, mais de faire comprendre la valeur de
la plateforme en passant d'une interface a l'autre dans un ordre naturel.

Le ton recommande : montrer que VIGIE-Coop ne remplace pas l'agent de
conformite. La plateforme detecte, explique, documente et accelere le travail,
mais la decision finale reste humaine.

## 1. Message d'ouverture

Commencer par le probleme.

> Dans une cooperative d'epargne et de credit, les operations suspectes ne sont
> pas toujours visibles transaction par transaction. Un client peut paraitre
> normal, chaque operation peut rester sous les seuils, et pourtant l'ensemble
> peut reveler un schema de fractionnement, un compte mule, une relation a
> risque ou une exposition PPE/sanction.

Puis annoncer la promesse.

> VIGIE-Coop est une plateforme locale de surveillance LBC/FT/FP pour Coopec.
> Elle aide les agents a detecter les signaux faibles, instruire les alertes,
> produire les rapports et conserver une trace explicable, sans envoyer les
> donnees sensibles dans le cloud.

Insister sur les trois principes :

- **Local et souverain** : application desktop, bases SQLite locales, assistant
  IA local via Ollama.
- **Explicable** : chaque alerte doit montrer les faits qui l'ont declenchee.
- **Non bloquant** : la plateforme alerte et recommande ; elle ne bloque jamais
  automatiquement un client ou une operation.

Transition :

> Je vais maintenant vous montrer le parcours complet, depuis la collecte du
> dossier au guichet jusqu'a l'instruction d'une alerte par la conformite.

## 2. Connexion et separation des roles

Interface : ecran de connexion.

Ce qu'il faut montrer :

- deux roles distincts : **front officer** et **agent de conformite** ;
- le front officer complete les dossiers ;
- l'agent de conformite instruit les alertes, consulte les risques, produit les
  documents et decide des suites.

Phrase utile :

> La separation des roles est importante : le guichet enrichit le dossier, mais
> il ne traite pas les alertes de conformite. Les actions sensibles restent
> reservees a la conformite.

Transition :

> Je commence par le guichet, parce que la qualite de detection depend d'abord
> de la qualite des informations client.

## 3. Parcours front officer : qualite du dossier client

Interface : espace **Front officer**.

Ordre de demonstration :

1. Ouvrir le tableau de bord front officer.
2. Montrer la liste des membres ou nouveaux dossiers.
3. Ouvrir une fiche membre.
4. Montrer les informations personnelles, pieces, mandataires, activite,
   contacts et elements incomplets.
5. Expliquer que le front officer complete le dossier avant transmission.

Ce qu'il faut expliquer :

- VIGIE-Coop n'est pas seulement un moteur d'alerte ; c'est aussi une hygiene
  de donnees.
- Les mandataires, beneficiaires effectifs, dirigeants et signataires sont
  essentiels pour construire le reseau.
- Les informations declarees servent ensuite au profilage comportemental.

Phrase utile :

> Ici, on evite un probleme tres courant : analyser une operation suspecte avec
> un dossier client incomplet. Le front officer consolide les informations qui
> alimenteront ensuite les modules de conformite.

Transition :

> Une fois les dossiers mieux structures, l'agent de conformite peut analyser
> les alertes avec beaucoup plus de contexte.

## 4. Tableau de bord conformite : vue de pilotage

Interface : **Tableau de bord conformite**.

Ce qu'il faut montrer :

- volume d'alertes ;
- alertes critiques ou urgentes ;
- repartition par familles de risque ;
- dossiers a instruire ;
- indicateurs de suivi.

Ce qu'il faut expliquer :

- le tableau de bord est l'ecran de pilotage quotidien ;
- il permet de prioriser les dossiers ;
- il donne une vision globale sans entrer tout de suite dans chaque client.

Phrase utile :

> L'agent de conformite commence ici. Il ne cherche pas au hasard dans la base :
> la plateforme lui montre ce qui merite une analyse prioritaire.

Transition :

> A partir de cette vue, on descend dans la file des alertes pour voir comment
> une alerte est expliquee et instruite.

## 5. File des alertes : point d'entree principal de l'analyse

Interface : **Alertes**.

Ordre de demonstration :

1. Afficher la liste des alertes.
2. Montrer les niveaux de gravite.
3. Montrer les familles : sanctions/PPE, profilage, regles locales, reseau si
   disponible.
4. Ouvrir une alerte representative, idealement un cas de fractionnement ou de
   compte mule.

Ce qu'il faut expliquer :

- une alerte n'est pas une preuve ;
- c'est un signal documente qui doit etre instruit ;
- l'agent voit la source de l'alerte, les motifs et les transactions liees.

Phrase utile :

> La plateforme ne dit pas "ce client est coupable". Elle dit : "voici des faits
> qui meritent une analyse, voici pourquoi, et voici les donnees a regarder".

Transition :

> Ouvrons maintenant un dossier d'alerte pour voir comment l'agent passe du
> signal brut a une analyse exploitable.

## 6. Dossier d'alerte : expliquer, instruire, tracer

Interface : **Dossier d'alerte**.

Ordre de demonstration :

1. Montrer le resume de l'alerte.
2. Montrer les motifs de detection.
3. Montrer les transactions concernees.
4. Montrer les comptes impliques.
5. Montrer les actions possibles : prise en charge, demande de complement,
   escalade, fiche d'analyse, rapport PDF.
6. Si le bouton existe sur le dossier, montrer l'assistant local comme aide
   contextuelle d'explication et de recommandation.

Ce qu'il faut expliquer :

- toutes les actions sont tracables ;
- l'alerte garde ses faits d'origine ;
- l'agent peut enrichir le dossier sans perdre la source de detection ;
- les recommandations sont des aides, pas des decisions automatiques.

Phrase utile :

> Le dossier d'alerte est le coeur operationnel : on y voit les faits, on
> documente l'analyse, on decide des suites, et on conserve une trace
> exploitable en audit.

Transition :

> Pour comprendre si l'operation est vraiment atypique, il faut comparer
> l'activite observee au profil habituel du client.

## 7. Fiche client et profil detaille

Interface : **Repertoire clients** puis **Fiche client**.

Ordre de demonstration :

1. Rechercher ou ouvrir le client lie a l'alerte.
2. Montrer les informations personnelles.
3. Montrer les comptes.
4. Montrer les mandataires, dirigeants, beneficiaires effectifs ou signataires
   selon le type de client.
5. Ouvrir l'onglet **Profil** du client.
6. Montrer le segment, le seuil courant, le revenu ou niveau d'activite declare,
   l'historique et les comportements habituels.

Ce qu'il faut expliquer :

- l'analyse ne doit pas etre isolee de la relation client ;
- le profil sert de baseline pour detecter les ecarts ;
- les virements de compte a compte doivent compter dans l'activite du client,
  pas seulement les depots et retraits ;
- le seuil n'est pas une verite absolue : il evolue avec l'historique et la
  validation humaine.

Phrase utile :

> Une operation de 2 millions peut etre normale pour un commerçant grossiste et
> atypique pour un salarie modeste. VIGIE-Coop ramene donc l'alerte au profil
> reel de la relation.

Transition :

> Passons maintenant au moteur qui apprend ce comportement et declenche les
> alertes statistiques.

## 8. Profilage comportemental

Interface : **Profilage**.

Ordre de demonstration :

1. Montrer la liste des profils.
2. Ouvrir un profil avec baseline mature.
3. Montrer les montants habituels, horaires, villes, frequence, types
   d'operations.
4. Montrer une alerte de depassement ou de cumul.
5. Expliquer le traitement des nouveaux clients avec historique faible.

Ce qu'il faut expliquer :

- le profilage n'est pas une boite noire ;
- les seuils sont calcules a partir de l'historique ;
- la plateforme distingue les clients avec assez d'historique et ceux qui sont
  encore trop recents ;
- les virements entre comptes doivent etre integres aux comportements, car ils
  peuvent porter des schemas de dispersion ou de centralisation.

Phrase utile :

> Le profilage comportemental detecte les ruptures : changement brusque de
> montant, d'horaire, de frequence, de canal ou de schema de virement.

Transition :

> Le comportement ne suffit pas. Certains risques viennent de l'identite meme
> du client ou de sa fonction : sanctions, PPE et rapprochements.

## 9. Sanctions, PPE et rapprochements d'identite

Interfaces : **Sanctions**, **Rapprochements**, eventuellement validations PPE.

Ordre de demonstration :

1. Ouvrir l'ecran sanctions/PPE.
2. Montrer une correspondance potentielle.
3. Expliquer le score de rapprochement et les donnees comparees.
4. Montrer la difference entre sanction et PPE.
5. Montrer les rapprochements d'identite pour eviter les doublons ou homonymies.

Ce qu'il faut expliquer :

- une correspondance de sanction doit etre traitee avec urgence, mais confirmee
  humainement ;
- une PPE n'est pas une personne interdite : elle demande une vigilance
  renforcee ;
- les homonymies sont courantes, surtout avec variations d'ecriture ;
- le systeme garde la trace de la confirmation ou du rejet.

Phrase utile :

> Ici encore, VIGIE-Coop ne remplace pas le jugement de l'agent. Il rapproche,
> il explique le rapprochement, puis l'agent confirme ou rejette.

Transition :

> Les modules precedents regardent surtout les personnes une par une. Or les
> schemas organises apparaissent souvent seulement quand on regarde le reseau.

## 10. Graphe de reseau : voir ce qu'une fiche individuelle cache

Interface : graphe reseau depuis le dossier d'alerte ou la fiche client.

Ordre de demonstration :

1. Ouvrir le reseau d'un client.
2. Montrer les liens de mandat.
3. Montrer les liens vers personnes morales : beneficiaires effectifs,
   dirigeants, representants, signataires.
4. Montrer les liens transactionnels : virements directs, beneficiaires communs,
   sources communes.
5. Sur une alerte de reseau ou de compte mule, montrer la portion coloree et les
   transactions concernees.

Ce qu'il faut expliquer :

- une personne peut sembler normale seule ;
- c'est sa position dans le graphe qui peut devenir suspecte ;
- les mandataires communs, chaines de mandat et relations societaires sont tres
  pertinents dans une cooperative ;
- le graphe aide a formuler une hypothese d'analyse, pas une condamnation.

Phrase utile :

> Le graphe est le module qui voit l'organisation. Il relie les personnes
> physiques, les personnes morales, les mandataires, les comptes et les flux.

Transition :

> Une fois les faits compris, l'agent peut demander une explication synthetique
> ou des recommandations immediates a l'assistant local.

## 11. Assistant IA local : explication et recommandations, sans cloud

Interface : bouton contextuel depuis un dossier d'alerte ou une fiche client.

Ce qu'il faut montrer :

- poser une question simple : "Pourquoi cette alerte a ete generee ?";
- demander : "Quelles operations sont les plus importantes ?";
- demander : "Quelles actions immediates recommandes-tu ?";
- montrer que la reponse reste prudente et professionnelle.

Ce qu'il faut expliquer :

- le modele tourne localement via Ollama ;
- modele principal : `gemma3:4b` ;
- modele de repli local : `llama3.2:3b` ;
- le frontend ne parle jamais directement a Ollama ;
- le LLM ne lit jamais la base de donnees ;
- le backend lui fournit seulement un contexte controle ;
- si Ollama est indisponible, le reste de l'application continue.

Phrase utile :

> L'assistant n'est pas un moteur de decision. C'est un outil d'explication :
> il reformule les faits disponibles, signale ce qui manque et propose des
> actions de diligence que l'agent reste libre de retenir.

Transition :

> Quand l'analyse est suffisamment documentee, l'agent doit produire des pieces
> formelles : fiche d'analyse, rapport d'alerte ou declaration.

## 12. Fiche d'analyse de soupcon

Interface : **Fiche d'Analyse de Soupcon**.

Ordre de demonstration :

1. Ouvrir la fiche depuis le dossier d'alerte.
2. Montrer les champs pre-remplis.
3. Cocher ou ajuster les indicateurs.
4. Montrer l'avis de l'agent.
5. Expliquer l'export PDF.

Ce qu'il faut expliquer :

- la fiche transforme l'alerte en analyse documentee ;
- elle reste modifiable par l'agent ;
- elle conserve les faits, l'analyse et l'avis technique ;
- elle sert de base a une eventuelle declaration.

Phrase utile :

> La fiche d'analyse est le passage du signal au dossier de conformite. Elle
> structure le raisonnement de l'agent.

Transition :

> Si l'analyse retient un soupcon a declarer, on passe alors au formulaire de
> declaration.

## 13. Declaration CENTIF et rapports PDF

Interfaces : **Declaration de Soupcon CENTIF**, **Rapports**.

Ordre de demonstration :

1. Ouvrir la declaration depuis la fiche d'analyse.
2. Montrer les informations pre-remplies.
3. Montrer les sections : organisme declarant, personne concernee, operations,
   indices, description et analyse.
4. Expliquer que rien n'est transmis automatiquement.
5. Exporter ou montrer l'export PDF.
6. Montrer aussi le rapport d'alerte PDF si disponible.

Ce qu'il faut expliquer :

- VIGIE-Coop prepare le dossier ;
- l'agent relit, complete et exporte ;
- la transmission officielle reste dans le circuit institutionnel ;
- les PDF facilitent l'audit et l'envoi a qui de droit.

Phrase utile :

> La plateforme ne fait pas une declaration automatique. Elle aide a produire
> un document complet, coherent et tracable.

Transition :

> Toutes les structures n'ont pas une API connectee a leur core banking. C'est
> pourquoi la plateforme prevoit aussi l'import de fichiers.

## 14. Import CSV et Excel depuis le core banking

Interface : **Imports**.

Ordre de demonstration :

1. Ouvrir l'ecran d'import.
2. Montrer les types de fichiers attendus : nouveaux comptes, transactions de
   la journee.
3. Expliquer le fonctionnement batch.
4. Montrer que les controles peuvent etre lances apres injection des donnees.

Ce qu'il faut expliquer :

- certaines Coopec n'ont pas d'API core banking ;
- l'import CSV/Excel permet quand meme d'exploiter la solution ;
- on perd le temps reel, mais pas la capacite d'analyse ;
- des que les donnees arrivent, les traitements peuvent produire alertes,
  profilage et reseau.

Phrase utile :

> VIGIE-Coop s'adapte au niveau de maturite technique de la structure : API si
> elle existe, fichiers CSV ou Excel sinon.

Transition :

> Une partie du suivi peut aussi etre consultee sur mobile, avec un perimetre
> volontairement restreint.

## 15. Mobile : suivi restreint des alertes urgentes

Interface : application mobile/PWA si elle est disponible pendant la demo.

Ce qu'il faut montrer :

- file d'alertes mobile ;
- correspondances de sanctions ;
- re-authentification avant detail sensible ;
- actions locales si presentes ;
- statut donnees en direct ou donnees locales.

Ce qu'il faut expliquer :

- le mobile ne remplace pas le poste de conformite ;
- il sert surtout aux alertes urgentes ;
- les donnees exposees sont limitees ;
- le niveau exact de connexion depend de l'infrastructure de l'institution.

Phrase utile :

> Le mobile est volontairement limite : on expose le minimum utile pour suivre
> l'urgence, sans ouvrir tout le dossier de conformite hors du poste principal.

Transition :

> Pour terminer, je resume l'architecture et les garanties de souverainete.

## 16. Architecture et garanties a rappeler en conclusion

Elements a citer rapidement :

- application desktop Windows avec Tauri ;
- backend Rust ;
- bases SQLite locales ;
- frontend TypeScript ;
- PDF generes localement ;
- assistant IA local via Ollama ;
- aucun appel cloud necessaire apres installation ;
- detection deterministe et explicable ;
- separation des roles ;
- traçabilite des actions sensibles.

Phrase utile :

> La valeur de VIGIE-Coop n'est pas seulement de detecter une alerte. C'est de
> couvrir toute la chaine : donnees client, detection, explication, reseau,
> analyse, decision humaine, rapport et conservation.

## 17. Ordre court pour une demo de 5 a 7 minutes

Utiliser cet ordre quand le temps est limite :

1. Connexion agent de conformite.
2. Tableau de bord conformite.
3. File des alertes.
4. Dossier d'alerte MEDJI Constant ou autre cas parlant.
5. Transactions concernees et graphe reseau.
6. Profil client et seuil comportemental.
7. Assistant IA local pour expliquer l'alerte.
8. Fiche d'analyse.
9. Declaration CENTIF ou rapport PDF.
10. Conclusion sur local, explicable, non bloquant.

Message de cloture :

> En quelques minutes, on est passe d'un signal brut a un dossier argumente,
> explicable et exportable. C'est exactement le besoin d'une Coopec : detecter
> plus tot, documenter mieux, et garder la decision entre les mains de l'agent.

## 18. Ordre complet pour une demo de 15 a 20 minutes

Utiliser cet ordre pour un jury technique ou metier :

1. Probleme et promesse.
2. Connexion et separation des roles.
3. Front officer : qualite du dossier client.
4. Tableau de bord conformite.
5. File des alertes.
6. Dossier d'alerte.
7. Fiche client complete.
8. Profilage comportemental.
9. Sanctions/PPE.
10. Rapprochements d'identite.
11. Graphe de reseau.
12. Assistant IA local.
13. Fiche d'analyse.
14. Declaration CENTIF.
15. Rapport PDF.
16. Import CSV/Excel.
17. Mobile.
18. Architecture locale et souveraine.
19. Limites assumees et prochaines etapes.

## 19. Questions probables du jury et reponses courtes

**Est-ce que l'IA prend la decision ?**

Non. L'IA explique et recommande des diligences. La decision finale appartient
a l'agent de conformite.

**Est-ce que les donnees partent dans le cloud ?**

Non pour l'architecture cible locale. Ollama tourne sur la machine, les bases
sont locales et le frontend communique avec le backend, pas avec un service
externe.

**Est-ce que l'application bloque automatiquement un compte ?**

Non. VIGIE-Coop alerte et documente. Toute mesure a effet reel doit etre
confirmee humainement.

**Pourquoi un graphe de reseau ?**

Parce qu'un compte mule ou un reseau organise peut sembler banal si chaque
personne est regardee seule. Le graphe revele les relations : mandataires,
beneficiaires effectifs, dirigeants, signataires et flux.

**Que faire sans API core banking ?**

Importer des fichiers CSV ou Excel : nouveaux comptes, transactions de la
journee, donnees client. Les traitements sont ensuite lances en batch.

**Pourquoi differencier PPE et sanction ?**

Une sanction peut impliquer des mesures urgentes apres verification. Une PPE
n'est pas interdite : elle demande une vigilance renforcee.

**Comment eviter les faux positifs ?**

Par l'explicabilite, la verification humaine, les rapprochements d'identite et
la comparaison au profil reel du client.

## 20. Points a ne pas oublier pendant la presentation

- Dire plusieurs fois : **alerte ne veut pas dire culpabilite**.
- Montrer que le systeme explique les faits, pas seulement un score.
- Ne pas promettre de transmission automatique a la CENTIF.
- Ne pas dire que le mobile expose tout le dossier.
- Insister sur la souverainete : local, Ollama, bases locales.
- Rappeler que les donnees de demo sont fictives.
- Parler de l'adaptation aux petites structures : import CSV/Excel.
- Revenir au benefice metier : gain de temps, meilleure traçabilite,
  meilleure priorisation, dossier plus solide.

