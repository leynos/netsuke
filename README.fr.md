<!-- markdownlint-disable MD013 MD033 MD041 -->

<div align="center">

[English](README.md) | [Deutsch](README.de.md) | [Español](README.es.md) |
[Français](README.fr.md) | [日本語](README.ja.md) |
[Português do Brasil](README.pt-BR.md) | [简体中文](README.zh-CN.md)

</div>

<!-- markdownlint-enable MD013 MD033 MD041 -->

# 🧵 Netsuke

[![Ask DeepWiki](https://deepwiki.com/badge.svg)](
https://deepwiki.com/leynos/netsuke)

*Un compilateur de système de build convivial : YAML et Jinja en entrée, Ninja
en sortie.*

Netsuke transforme un `Netsukefile` lisible en un graphe de compilation Ninja
statique et validé. Il conserve le travail dynamique dans un manifeste de plus
haut niveau et laisse l'exécution rapide et incrémentale à
[Ninja](https://ninja-build.org/).

Site web : <https://df12.studio/netsuke>

______________________________________________________________________

## Pourquoi Netsuke ?

- **Manifestes lisibles** : décrivez les règles, les cibles, les
  dépendances et les valeurs par défaut en YAML plutôt que dans un langage
  sensible aux tabulations.
- **Planification dynamique** : utilisez les variables Jinja, les macros,
  `foreach`, `when` et le glob avant que Netsuke ne crée le graphe de
  compilation.
- **Exécution statique** : inspectez le fichier Ninja généré ou affichez le
  graphe avant d'exécuter la moindre commande de build.
- **Diagnostics utiles** : bénéficiez d'erreurs contextualisées à la source,
  d'une sortie localisée, d'un suivi de progression et d'une sortie de commande
  canonique `--json` lisible par une machine.
- **Aucune chaîne d'outils imposée** : utilisez le même modèle de manifeste
  pour Rust, C, Python, les projets web, ou tout ce qu'une commande peut
  construire.

______________________________________________________________________

## Démarrage rapide

### Prérequis

Netsuke a besoin de [Ninja](https://ninja-build.org/) dans le `PATH`. Les
paquets Linux ci-dessous l'installent pour vous.

Compiler Netsuke depuis les sources nécessite en outre la chaîne d'outils Rust
nightly datée épinglée dans [`rust-toolchain.toml`](rust-toolchain.toml) ;
`rustup` l'installe automatiquement dans un clone du dépôt. Netsuke se compile
avec le vérificateur d'emprunts Polonius, qui reste réservé à nightly jusqu'à
sa stabilisation ; voir
[ADR-0006](docs/adrs/adr-0006-adopt-the-polonius-borrow-checker-on-a-pinned-nightly-toolchain.md).
Un binaire prêt à l'emploi ou un paquet ne nécessite aucune chaîne d'outils
Rust.

### Installation

Netsuke v0.1.0 est disponible sur crates.io. Lorsque
[`cargo binstall`](https://github.com/cargo-bins/cargo-binstall) est
disponible, préférez-le : il récupère un binaire de version prêt à l'emploi et
évite l'exigence de chaîne d'outils ci-dessous.

```sh
cargo binstall netsuke-build
```

Construire depuis le registre s'exécute en dehors d'un clone du dépôt, la
chaîne d'outils épinglée n'est donc pas détectée automatiquement ;
sélectionnez-la explicitement :

```sh
rustup toolchain install nightly-2026-11-10
cargo +nightly-2026-11-10 install netsuke-build
```

Des installateurs prêts à l'emploi sont disponibles depuis la version GitHub
[v0.1.0](https://github.com/leynos/netsuke/releases/tag/v0.1.0) :

| Plateforme | Architectures                       | Paquets                         |
| ---------- | ----------------------------------- | ------------------------------- |
| Linux      | x86-64 (`amd64`) et Arm64 (`arm64`) | Debian (`.deb`) et RPM (`.rpm`) |
| macOS      | Intel x86-64 et Apple silicon Arm64 | Paquet d'installation (`.pkg`)  |
| Windows    | x64 et Arm64                        | Installateur Windows (`.msi`)   |

Les paquets Linux et macOS installent la page de manuel `netsuke` et la
complétion shell pour Bash, Zsh et Fish. Les paquets Linux déclarent aussi
`ninja-build` comme dépendance ; installez Ninja séparément lorsque vous
utilisez l'installateur macOS ou Windows.

Le MSI Windows s'installe dans `C:\Program Files\netsuke`, fournit l'aide et la
complétion PowerShell, et ne met pas à jour `PATH`. Il met à niveau sur place
une installation v0.1.0-beta4 et la déplace hors de
`C:\Program Files (x86)\netsuke`; supprimez toute entrée de `PATH` qui désigne
encore l'ancien répertoire.

Les paquets d'installation n'ont pas de fichiers de somme de contrôle associés
; les archives de `cargo binstall` en ont. Consultez le
[guide de l'utilisateur](docs/users-guide.md#install-netsuke) pour les
commandes spécifiques à chaque plateforme, la configuration de la complétion
shell et la
[configuration sous Windows](docs/users-guide.md#complete-windows-setup).

Pour installer le clone des sources actuel avec Cargo :

```sh
git clone https://github.com/leynos/netsuke.git
cd netsuke
cargo install --path .
```

Sous Linux, une compilation depuis un clone du dépôt effectue l'édition de
liens avec [`mold`](https://github.com/rui314/mold) ; installez-le donc au
préalable : `make install-build-tools` décompresse la version épinglée dans
`~/.local/bin`, qui doit ensuite figurer dans le `PATH`. macOS et Windows ne
nécessitent rien de plus. Le
[guide de l'utilisateur](docs/users-guide.md#build-from-a-source-checkout)
explique le standard de build et la façon de s'en passer.

### Votre premier build

Créez un nouveau répertoire et ajoutez un fichier nommé `Netsukefile`:

```yaml
netsuke_version: "1.0.0"

targets:
  - name: hello.txt
    command: "echo 'Hello from Netsuke!' > hello.txt"

defaults:
  - hello.txt
```

Exécutez Netsuke, puis inspectez le résultat :

```sh
netsuke
cat hello.txt
```

La seconde commande affiche `Hello from Netsuke!`. Consultez le
[guide de démarrage rapide](docs/quickstart.md) pour les variables, les modèles
et `foreach`, puis utilisez le
[guide de la bibliothèque standard de modèles](docs/stdlib-yaml-and-jinja-guide.md)
pour chaque assistant de chemin, de collection, de système de fichiers, de
temps, de commande, d'environnement, de glob et de réseau.

______________________________________________________________________

## Netsukefiles du monde réel

Les canaris d'admission de version de Netsuke sont trois dépôts en aval
maintenus dont les propres manifestes `Netsukefile` exécutent de véritables
contrôles de qualité. Ils montrent Netsuke orchestrant des flux de travail
Rust, Python, documentaires et multiplateformes existants, et pas seulement de
petits manifestes synthétiques.

| Exemple en aval   | Manifeste épinglé                                                                                                      | Ce qu'il démontre                                                                                                                                                 |
| ----------------- | ---------------------------------------------------------------------------------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Repovec Appliance | [`Netsukefile`](https://github.com/leynos/repovec-appliance/blob/e8f9d709a53f504344230ef52298aeb20b5b7721/Netsukefile) | Agrégat `all` séquentiel ; formatage, lint et tests sur tout l'espace de travail ; création du paquet `repovec-core` sans la compilation de vérification de Cargo |
| MXD               | [`Netsukefile`](https://github.com/leynos/mxd/blob/737048017901868a885ae23dcd4c0473242eb765/Netsukefile)               | Voies PostgreSQL, SQLite et `wireframe-only` sélectionnées par `MXD_BACKEND`, sans interférence entre les voies de fonctionnalités                                |
| OrthoConfig       | [`Netsukefile`](https://github.com/leynos/ortho-config/blob/2e5c291a53720057d539fb4773efdbf25232f59f/Netsukefile)      | Contrôles mixtes Rust, Python, Markdown et configuration générée, y compris la validation native Windows et PowerShell                                            |

Les liens épinglent chaque manifeste à la révision exécutée par son canari, et
non à la branche par défaut actuelle du dépôt. Le document sur les
[canaris de migration pour l'admission de version](docs/release-admission-canaries.md)
explique les révisions épinglées, l'exécution des canaris, leurs frontières de
migration délibérées et leur relation avec l'admission de version
([#598](https://github.com/leynos/netsuke/issues/598), [PR #780](https://github.com/leynos/netsuke/pull/780)).

Sur les demandes de tirage, les mêmes canaris ne s'exécutent que lorsque la
demande est marquée comme prête pour révision ou rouverte. Ce sont des
contrôles indicatifs qui ne bloquent jamais une fusion, de sorte qu'un job de
canari individuel peut échouer alors que le flux de travail agrégé signale un
succès. La publication est fail-closed : une version n'est admise que lorsque
tous les canaris ont réussi sur le commit de version. Ces manifestes sont des
illustrations maintenues d'une orchestration réelle, et non la preuve qu'une
exécution particulière est au vert ; le comportement des contrôles indicatifs
est décrit dans [l'enquête CI](https://github.com/leynos/netsuke/issues/1248).

______________________________________________________________________

## Fonctionnalités

Netsuke v0.1.0 fournit :

- l'analyse de manifestes YAML 1.2 avec validation des clés en double et du
  schéma ;
- les variables Jinja, les macros, `foreach`, `when`, le glob, les
  assistants d'environnement, la découverte d'exécutables et des assistants
  réseau à activation explicite ;
- des règles, cibles, actions et valeurs par défaut réutilisables, ainsi que
  des dépendances explicites, implicites et sans ordre, y compris des agrégats
  ne comportant que des dépendances, qui n'ont pas besoin de recette ;
- la découverte des cibles et des actions via `netsuke help targets`, y
  compris les entrées conditionnelles sans rendu de recette ;
- un graphe de compilation intermédiaire déterministe avec des
  vérifications de sorties en double, de règles manquantes et de cycles ;
- l'exécution des recettes historiques Windows via Windows PowerShell par
  défaut, avec une voie de compatibilité explicite via Git Bash ou MSYS2 ;
- la génération et l'exécution de Ninja, ainsi que `clean` et la génération
  autonome de manifestes ;
- des cibles `console: true` à activation explicite, qui affichent au fil de
  l'eau la sortie des tâches longues, et `dependency_order: serial` pour
  exécuter dans l'ordre une liste `deps` directe ;
- des graphes de dépendances reproductibles au format Graphviz DOT ou en
  HTML autonome et accessible ;
- une configuration en couches, une sortie localisée, des préférences
  d'accessibilité, un suivi de progression, la mesure du temps par étape, et
  des résultats ou diagnostics JSON versionnés ;
- la complétion shell, une page de manuel et l'aide PowerShell dans les
  paquets de la version ;
- une évaluation bornée des manifestes, des politiques d'accès au réseau et à
  `env()` contrôlées par l'opérateur, et des filtres de lecture de fichiers
  bornés ;
- une analyse sémantique en lecture seule avec `netsuke check` pour repérer
  les erreurs probables de manifeste, les problèmes de portabilité et les
  risques liés au cache ou au déterminisme ; activation facultative via la
  fonctionnalité Cargo `lint` jusqu'à v0.2.0, absente des binaires de la
  version v0.1.0 ; voir la section
  [Analyser un manifeste avec `netsuke check`](docs/users-guide.md#lint-a-manifest-with-netsuke-check)
  du guide de l'utilisateur ;
- une couverture de tests unitaires, comportementaux, d'intégration, par
  propriétés, par snapshot, et une couverture initiale de vérification Kani.

L'émission déterministe est une garantie publiée : pour un manifeste, un
environnement, une plateforme, une sélection de shell de recette et une version
de Netsuke fixes, `netsuke generate` produit une sortie identique octet pour
octet, y compris chaque fichier annexe dyndep. La stabilité des octets entre
versions de Netsuke, entre plateformes ou entre sélections de shell n'est
**pas** garantie. Le
[contrat de déterminisme](docs/adrs/adr-0030-ninja-emission-determinism-contract.md)
énonce la garantie, ses préconditions et ses exclusions.

______________________________________________________________________

## Sécurité et interpolation des commandes

Un `Netsukefile` exécute des commandes et peut utiliser des assistants de
gabarit impurs. Traitez-le avec le même soin qu'un `Makefile`: relisez les
manifestes non fiables avant de les exécuter. Netsuke réduit certaines erreurs
de mise entre guillemets ; ce n'est pas un bac à sable.

- **Netsuke ne réécrit que deux marqueurs.** `{{ ins }}` et `{{ outs }}`
  deviennent des chemins d'entrée et de sortie, dans les recettes `command:`
  comme `script:`. `$in`, `$out`, `$ins`, `$outs`, `$input`, `$output` et
  `$PATH` restent des variables du shell.
- **Netsuke ne protège que ses propres chemins.** Chaque chemin substitué est
  mis entre guillemets pour le shell qui exécute la recette. Les valeurs Jinja
  arbitraires, les blocs `raw` et les fragments de shell écrits à la main ne le
  sont pas : n'interpolez donc pas de valeurs non fiables dans une commande.
- **Netsuke refuse les emplacements de marqueur dangereux.** Un marqueur placé
  entre accents graves ou dans `$( … )`, ou dans une chaîne PowerShell, est
  rejeté avant l'exécution de Ninja. Les accents graves et les `$( … )` que
  vous écrivez sans marqueur s'exécutent toujours.

Avec un fichier `input.txt` existant, ce manifeste POSIX copie son contenu vers
`output.txt` et vérifie que le `PATH` du shell n'est pas vide :

```yaml
netsuke_version: '1.0.0'
targets:
  - name: output.txt
    sources: input.txt
    command: 'cat {{ ins }} > {{ outs }} && test -n "$PATH"'
defaults: [output.txt]
```

La
[limite de sécurité du guide de l'utilisateur](docs/users-guide.md#review-the-safety-boundary)
donne les règles complètes pour chaque shell, avec des exemples de ce que
Netsuke protège et rejette, et
[ADR-0027](docs/adrs/adr-0027-command-placeholder-contract.md) consigne les
décisions. Netsuke est antérieur à la version 1.0 ; les interfaces peuvent
encore changer.

______________________________________________________________________

## État de la version et du développement

Netsuke v0.1.0 est la première version complète, et elle est utile pour les
builds locaux du quotidien. Ce n'est pas une déclaration selon laquelle Netsuke
serait achevé ou que chaque interface serait stable : le pipeline du
compilateur et le flux de build local ordinaire sont substantiels, tandis que
l'interface en ligne de commande, le vocabulaire de configuration et le modèle
de recette avancé restent pré-stables.

Épinglez la version de Netsuke dans vos automatisations et attendez-vous à ce
que certains noms de commandes, options, schémas de diagnostic et détails de
manifeste changent avant la version 1.0.

Limitations connues dans la v0.1.0 :

- les recettes restent des chaînes shell : les scripts Unix utilisent
  `/bin/sh -e`, les recettes historiques Windows utilisent Windows PowerShell
  par défaut, et la voie de compatibilité Bash sous Windows nécessite une
  activation explicite ; les arguments d'exécutable structurés et les mappages
  d'environnement de recette ne sont pas encore implémentés ;
- les imports de dépendances générés par le compilateur, comme les
  depfiles GCC, sont prévus mais ne font pas encore partie du modèle de
  manifeste ;
- `--json` émet exactement un document de résultat ou de diagnostic
  versionné par commande, mais le schéma peut encore changer avant la version
  1.0 ;
- l'accessibilité nécessite encore une vérification avec des technologies
  d'assistance.

Vous venez d'une beta de la v0.1.0 ? Le
[guide de migration](docs/v0-1-0-migration-guide.md) indique ce qu'il faut
modifier, classé selon la beta d'où vous venez. Le changement que rencontrent
la plupart des manifestes est que `$in` et `$out` sont désormais des variables
shell ordinaires dans toutes les recettes : utilisez `{{ ins }}` et
`{{ outs }}` pour la substitution de chemins de Netsuke.

[sécurité et interpolation des commandes](#sécurité-et-interpolation-des-commandes)
et la
[limite de sécurité du guide de l'utilisateur](docs/users-guide.md#review-the-safety-boundary).

______________________________________________________________________

## La suite

Le travail postérieur à la v0.1.0 s'organise autour de trois priorités :

1. **Stabiliser le contrat de la ligne de commande** : renforcer les noms
   canoniques de commandes et d'options, les garde-fous non interactifs, des
   codes de sortie stables, une sortie bornée et des documents `--json`
   versionnés.
2. **Rendre les recettes plus sûres et plus claires** : ajouter des
   arguments d'exécutable structurés, des mappages d'environnement, des imports
   de dépendances du compilateur et un meilleur retour sur les actions
   conditionnelles.
3. **Renforcer la confiance** : étendre la couverture Kani et des tests par
   propriétés, vérifier l'accessibilité avec des technologies d'assistance et
   ajouter une couverture de non-régression pour le rendu du terminal.

Le travail à plus long terme explore le contexte lisible par machine, les
profils, l'historique des exécutions, la livraison d'artefacts et un retour
local-first pour les flux de travail humains et agentiques. La
[feuille de route](docs/roadmap.md) suit la séquence détaillée et la
progression actuelle.

______________________________________________________________________

## En savoir plus

- [Guide de démarrage rapide](docs/quickstart.md) — construisez quelque
  chose en cinq minutes.
- [Guide de l'utilisateur](docs/users-guide.md) — référence des manifestes
  et des commandes.
- [Bibliothèque standard des gabarits](docs/stdlib-yaml-and-jinja-guide.md) —
  chaque assistant Jinja, avec des exemples.
- [Guide de migration](docs/v0-1-0-migration-guide.md) — passer d'une beta de
  la v0.1.0.
- [Document de conception](docs/netsuke-design.md) — architecture et
  justification des choix de conception.
- [Guide du développeur](docs/developers-guide.md) — flux de travail de
  développement et portes qualité.
- [Feuille de route](docs/roadmap.md) — fondations achevées et travaux
  prévus.

______________________________________________________________________

## Licence

ISC — voir [LICENSE](LICENSE) pour plus de détails.

______________________________________________________________________

## Contribuer

Les contributions sont les bienvenues. Commencez par le
[guide du développeur](docs/developers-guide.md) ; les contributeurs
automatisés doivent également suivre [AGENTS.md](AGENTS.md).
