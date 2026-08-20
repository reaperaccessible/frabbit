# Ajouter Syntherceptor au catalogue FRABBIT

État : plan d'implémentation, rien n'est codé.
Rédigé le 2026-08-20, sur la base de FRABBIT 1.0.15 (`Cargo.toml:26`) et de
Syntherceptor 2026.6.25.19.

---

## 1. Pourquoi ce paquet

Syntherceptor est un synthétiseur SAPI 5 qui parle en utilisant NVDA. Les
applications qui dépendent de SAPI 5 pour leur accessibilité — **Komplete
Kontrol** et **Surge XT** en tête — cessent d'utiliser une voix système
distincte et adoptent la voix, le débit et les réglages NVDA de
l'utilisateur. Il évite aussi que deux voix parlent en même temps et permet
d'interrompre la parole au clavier.

C'est le chaînon manquant entre deux paquets déjà présents dans FRABBIT :
`surge-xt` et `reakontrol` (ce dernier servant précisément les claviers
Native Instruments). Syntherceptor est du même auteur que ReaKontrol,
James Teh.

- Site : <https://syntherceptor.jantrid.net/>
- Dépôt : `jcsteh/syntherceptor`, licence GPL 2.0
- Windows uniquement (aucun asset macOS publié)

---

## 2. Ce que publie l'amont

Un tag de release **statique et cumulatif** nommé `snapshots`, qui contient
tous les installateurs successifs. Au 2026-08-20 il en contient huit, de
`2025.12.23.5` à `2026.6.25.19`. Le nom de l'asset porte la version :

```
syntherceptor_<AAAA>.<M>.<J>.<build>.<sha8>.exe
    exemple : syntherceptor_2026.6.25.19.cb5c0899.exe   (440 624 octets)
```

Point d'API :

```
https://api.github.com/repos/jcsteh/syntherceptor/releases/tags/snapshots
```

Un seul asset par build — pas de déclinaison par architecture : le même
`.exe` contient les binaires x86 **et** x64.

---

## 3. Ce que fait l'installateur (mesuré, pas supposé)

Constaté en inspectant le binaire `syntherceptor_2026.6.25.19.cb5c0899.exe`
et une installation réelle sous Windows 11 :

- **Moteur NSIS** (chaînes `Nullsoft` à l'offset 58614, `NSIS` à 35218).
  Donc `/S` pour le mode silencieux, `/D=<dossier>` pour rediriger la cible.
- **Manifeste `requestedExecutionLevel level="requireAdministrator"`** :
  l'élévation est obligatoire, pas opportuniste.
- **Aucune ressource `VERSIONINFO`** dans le `.exe` ni dans les DLL posées.
- **Non signé numériquement.**
- Cible par défaut : `C:\Program Files\syntherceptor`

Arborescence installée :

```
C:\Program Files\syntherceptor\
    Uninstall.exe                     71 559 o
    x64\nvdaControllerClient.dll     262 808 o
    x64\syntherceptor.dll            124 928 o
    x86\nvdaControllerClient.dll     210 584 o
    x86\syntherceptor.dll            102 912 o
```

Clé de désinstallation — `HKLM\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\Syntherceptor`
(nom littéral NSIS, **pas** un GUID `_is1` comme Surge XT) :

```
DisplayName     : Syntherceptor
DisplayVersion  : 1.0
Publisher       : James Teh
InstallLocation : C:\Program Files\syntherceptor
UninstallString : C:\Program Files\syntherceptor\Uninstall.exe
```

Il enregistre également un token de voix SAPI nommé `syntherceptor` sous
`HKLM\SOFTWARE\Microsoft\Speech\Voices\Tokens`, dans la ruche 64 bits **et**
dans `WOW6432Node`, avec `CLSID = {a2f5f730-cf28-4ac7-8f7f-0e69a6d10c35}`.

### 3.1 Le problème central : aucune version installée n'est lisible

`DisplayVersion` vaut `1.0`. Le token de voix annonce `Version = 1.0`. Les
DLL n'ont pas de ressource de version. Ces trois valeurs sont figées dans le
script NSIS amont et ne bougeront pas d'une release à l'autre.

**Conséquence de conception :** la stratégie de Surge XT — lire
`DisplayVersion` dans la clé de désinstallation
(`detection.rs:1116-1159`) — est inapplicable telle quelle. Voir §5.

---

## 4. Le piège n°1 : le tag `snapshots` est cumulatif

Surge XT est le modèle structurel évident (tag statique, version dans le nom
de l'asset), **mais sa logique de sélection est fausse ici**.

Le résolveur d'artefact de Surge XT retourne le **premier** asset qui
correspond (`artifact.rs:838-857`) et son parseur de version fait un
`find_map`, donc également le premier (`latest.rs:393-404`). C'est sûr pour
le tag `Nightly`, qui ne contient qu'une seule date à la fois. C'est **faux**
pour `snapshots`, qui en contient huit et n'offre aucune garantie d'ordre
dans le tableau `assets[]` renvoyé par l'API GitHub.

Le modèle à suivre est donc **ReaKontrol**, qui conserve le maximum via
`cmp_lenient` — `latest.rs:330-347` côté version et `artifact.rs:748-776`
côté artefact :

```rust
let mut latest: Option<Version> = None;
for asset in assets {
    let Some(name) = asset.get("name").and_then(Value::as_str) else { continue; };
    let Some(version) = syntherceptor_version_from_asset_name(name) else { continue; };
    latest = Some(match latest {
        Some(current) if current.cmp_lenient(&version).is_ge() => current,
        _ => version,
    });
}
```

### Piège n°2, corollaire : cohérence version ↔ artefact

Les deux côtés relisent le même JSON **indépendamment**, par deux appels HTTP
séparés, sans cache partagé — `latest.rs:386-390` le documente
explicitement. Si les deux sélecteurs n'appliquent pas exactement la même
règle de tri et de filtrage, le plan annoncera « mise à jour vers X » et
téléchargera Y. À couvrir par un test avec un payload multi-versions
(cf. §8).

Le tableau `assets[]` de GitHub expose aussi un champ `created_at`, non
utilisé aujourd'hui dans le dépôt ; trier dessus est une alternative
défendable, mais rester sur `cmp_lenient` garde une seule convention.

### Format de version retenu

`Version::parse("2026.6.25.19.cb5c0899")` produit
`numeric_parts() == [2026, 6, 25, 19, 5, 899]` (`version.rs:27-49`) : les
quatre premiers champs dominent l'ordre, ce qui est correct. Les chiffres
parasites issus du sha ne départagent que deux builds de même horodatage,
cas qui ne se produit pas.

Garder le token complet, sha compris, comme le fait Surge XT. Attention :
`version.raw()` devient un composant de chemin de cache
(`artifact.rs:233-235`, seule la virgule y est échappée) — le token ne doit
donc jamais contenir `/`, `\` ni `:`, ce qui est acquis ici.

`Version::parse` accepte presque n'importe quelle chaîne contenant un
chiffre (`version.rs:15-20`). La validation stricte du format d'asset doit
être faite dans l'extracteur, sur le modèle de `surge_xt_parse_nightly_token`
(`latest.rs:462-485`) : vérifier le préfixe `syntherceptor_`, le suffixe
`.exe`, et la forme numérique des champs. Sans cela, un futur asset annexe
(`-debug`, `.zip`, symboles) empoisonnerait la version détectée.

---

## 5. Conception de la détection

Rappel du pipeline (`detection.rs:108-216`), dans l'ordre :

1. Reçu FRABBIT vérifié → `frabbit-receipt`, `Confidence::High`
2. Reçu en désaccord + fichiers présents → `frabbit-receipt-mismatch`, `Medium`
3. Fichiers `UserPlugins` par préfixe/suffixe du manifeste
4. Crochets par paquet (c'est là que se branche Surge XT, `detection.rs:167-181`)
5. Sondes génériques (registre OSARA/ReaPack, `file_version_metadata`)

Syntherceptor n'écrit **rien** dans `<resource>/UserPlugins` : les étapes 3
et 5 ne donnent rien.

### La source de vérité de la version doit être le reçu FRABBIT

`PackageReceipt` (`receipt.rs:30-38`) stocke `version`, `source_url`,
`source_sha256` et la liste des fichiers installés. `build_installed_file_receipt`
(`receipt.rs:168-188`) accepte des **chemins absolus** hors du dossier
ressource : il tente `strip_prefix(resource_path)` et retombe sur le chemin
absolu si ça échoue. C'est exactement ce que fait Surge XT via
`receipt_paths` (`operation/surge_xt.rs:121-126`), qui renvoie des chemins
absolus filtrés par `exists()`.

`verify_package_receipt` (`receipt.rs:133+`) compare **existence et taille
seulement**, jamais le SHA-256 — décision de performance documentée
`receipt.rs:117-132`. Les DLL de Syntherceptor changent de taille entre
versions, donc la sonde est effective en pratique.

### Le crochet propre : constater la présence, sans inventer de version

Puisque le registre ne porte aucune version utilisable, le crochet doit
retourner `installed: true` avec `version: None` — ce que `ComponentDetection`
autorise (`version: Option<Version>`). Le schéma proposé :

```rust
// Syntherceptor writes nothing under <resource>/UserPlugins: the SAPI
// voice DLLs land in Program Files and the voice token in the Speech
// registry hive. The NSIS uninstall key is the presence signal, but its
// DisplayVersion is hardcoded to "1.0" upstream and never tracks the
// real build — so we report presence without a version and let the
// FRABBIT receipt carry the version we actually installed.
const SYNTHERCEPTOR_NSIS_UNINSTALL_KEY: &str = "Syntherceptor";
```

`read_uninstall_value` (`frabbit-platform/src/registry.rs:26-27` et
`:67-69`) balaie `HKCU`, puis `HKLM` vue 64 bits, puis `HKLM\WoW6432Node` :
la clé sera trouvée. Lire `InstallLocation` plutôt que `DisplayVersion`, sur
le modèle du crochet JAWS-scripts (`detection.rs:1050-1087`) qui lit déjà
une valeur arbitraire de la clé.

Détecteurs à déclarer dans le manifeste : `["frabbit_receipt"]` seul. Ne pas
inclure `file_version_metadata`, qui ne trouverait rien et brouillerait le
diagnostic.

### Conséquence assumée, à documenter dans le changelog

Une installation manuelle préexistante — cas de figure courant, puisque le
site distribue l'installateur directement — sera vue comme « installé,
version inconnue ». FRABBIT proposera donc de (ré)installer par-dessus. Le
`/S` NSIS étant idempotent, c'est sans danger, et le reçu produit rétablit un
suivi de version correct dès la première opération FRABBIT. C'est le
comportement souhaitable ; il faut simplement que le libellé ne parle pas
d'une « mise à jour » quand la version installée est inconnue.

---

## 6. Élévation et exécution

`package_requires_elevation` (`operation/mod.rs:1398-1417`) :

```rust
    match artifact.package_id.as_str() {
        crate::package::PACKAGE_JAWS_SCRIPTS => true,
        crate::package::PACKAGE_REAPER => !target_likely_portable(resource_path, target_app_path),
        _ => false,
    }
```

Surge XT n'y figure pas : son installateur Inno Setup déclenche son propre
UAC. **Syntherceptor doit y figurer**, comme JAWS-scripts. Un installateur
NSIS marqué `requireAdministrator` lancé avec `/S` depuis un parent non élevé
ne montre pas d'invite et **ne fait rien, silencieusement** — c'est
précisément le cas documenté `operation/mod.rs:1392-1394`. Retourner `true`
pour `PACKAGE_SYNTHERCEPTOR`.

Corollaire : envisager `planned_freshness_paths` (`operation/mod.rs:1613-1618`),
aujourd'hui réservé à JAWS-scripts, qui sert justement à attraper ces
installations « réussies sans rien faire ». La vérification de fraîcheur
compare l'horodatage des chemins attendus.

Le chemin élevé (`upstream.rs:192-228`) traite déjà le code de sortie 1223
(`ERROR_CANCELLED`) comme un refus d'UAC utilisateur et non comme un échec
technique.

### Arguments d'installation

```rust
/// NSIS silent-install switch. Syntherceptor's installer is NSIS
/// (Nullsoft), not Inno Setup, so the Surge XT flag set does not apply:
/// `/S` is the whole unattended contract, and it is case-sensitive.
/// The installer manifest declares requireAdministrator, so this must
/// run under an already-elevated parent — see package_requires_elevation.
fn syntherceptor_nsis_arguments() -> Vec<String> {
    vec!["/S".to_string()]
}
```

**À valider avant d'écrire le code** : `/S` n'a pas été testé, pour ne pas
perturber une installation qui fonctionne. Le vérifier sur une machine de
test, en contrôlant que les cinq fichiers apparaissent et que le token de
voix `syntherceptor` est bien enregistré dans les deux ruches. Vérifier au
passage si `Uninstall.exe /S` fonctionne, pour un éventuel `uninstall_steps`.

### Chemins de vérification

`verification_paths` est une **conjonction** : tous les chemins listés
doivent exister, sinon la vérification post-installation échoue
(`upstream.rs:230-241`). Le commentaire `operation/surge_xt.rs:87-93`
documente ce piège pour les deux racines Common Files.

Ici, aucune ambiguïté : les deux sous-dossiers sont toujours créés ensemble.

**Le helper singulier n'existe pas encore.** `frabbit-platform/src/paths.rs`
expose `windows_program_files_dirs()` au pluriel (`paths.rs:30`, renvoie un
`Vec` avec `%ProgramFiles%` puis `%ProgramFiles(x86)%`), mais pas
d'équivalent singulier. La convention du dépôt est explicite dans le
commentaire de `windows_common_program_files_dirs` (`paths.rs:41-49`) : le
pluriel est réservé au **code de détection** qui scanne les deux racines
d'architecture, le singulier au **code de cible d'installation et de
vérification** qui ne doit affirmer que le chemin réellement écrit.

Il faut donc ajouter, à côté de `windows_common_program_files_dir`
(`paths.rs:67-69`) et sur le même modèle :

```rust
/// `%ProgramFiles%` only — the native (64-bit on modern Windows)
/// program root. Use this for install-target / verification code that
/// needs to assert *the* path a 64-bit installer wrote into, rather
/// than scanning both architecture roots. Returns `None` on hosts where
/// the variable isn't set.
pub fn windows_program_files_dir() -> Option<PathBuf> {
    env::var_os("ProgramFiles").map(PathBuf::from)
}
```

Le NSIS de Syntherceptor cible `$PROGRAMFILES64`, donc bien
`C:\Program Files\syntherceptor` y compris pour son sous-dossier `x86` — la
racine `(x86)` n'est jamais utilisée.

```rust
pub(super) fn verification_paths(platform: Platform) -> Vec<PathBuf> {
    match platform {
        Platform::Windows => {
            let Some(program_files) = frabbit_platform::windows_program_files_dir() else {
                return Vec::new();
            };
            let root = program_files.join("syntherceptor");
            vec![
                root.join("x64").join("syntherceptor.dll"),
                root.join("x86").join("syntherceptor.dll"),
            ]
        }
        Platform::MacOs => Vec::new(),
    }
}
```

---

## 7. Checklist d'implémentation

Ordre conseillé : manifeste → version → artefact → opération → détection →
UI → locales → changelog.

### 7.1 `crates/frabbit-core/embedded/packages/builtin-packages.json`

Nouvelle entrée en fin de tableau, calquée sur Surge XT
(`builtin-packages.json:170-191`) :

```json
{
  "id": "syntherceptor",
  "display_name": "Syntherceptor",
  "display_name_key": "package-syntherceptor",
  "display_description_key": "package-syntherceptor-description",
  "package_kind": "user_plugin_binary",
  "required": false,
  "recommended": false,
  "supported_platforms": ["windows"],
  "supported_architectures": ["x64", "arm64", "arm64-ec"],
  "latest_version_provider": "syntherceptor_snapshots",
  "artifact_provider": "syntherceptor_snapshots",
  "detectors": ["frabbit_receipt"],
  "install_steps": ["run_upstream_installer"],
  "uninstall_steps": [],
  "backup_policy": "none",
  "user_plugin_prefixes": [],
  "user_plugin_suffixes": { "windows": [] }
}
```

`"recommended": false` est **obligatoire** : le test
`default_desired_packages_are_recommended_manifest_packages`
(`package.rs:611-618`) compare un vecteur exact `[reaper, osara, sws]`.

Le manifeste est parsé par `embedded_package_manifest` (`package.rs:328-331`),
qui **panique** si le JSON est invalide — une virgule en trop fait tomber
tous les tests d'un coup.

### 7.2 `crates/frabbit-core/src/package.rs`

- Constante, après `package.rs:14` :
  `pub const PACKAGE_SYNTHERCEPTOR: &str = "syntherceptor";`
  L'ID doit être identique au champ `id` du JSON **et** au suffixe des clés
  Fluent `package-<id>`.
- Variante `LatestVersionProvider::SyntherceptorSnapshots` (`package.rs:109-140`) —
  l'enum est `#[serde(rename_all = "snake_case")]`, d'où
  `"syntherceptor_snapshots"` en JSON.
- Variante `ArtifactProvider::SyntherceptorSnapshots` (`package.rs:142-169`).
- Test `package.rs:443` : `assert_eq!(manifest.packages.len(), 8)` → **9**.
- Ajouter un bloc d'assertions sur le modèle de celui de Surge XT
  (`package.rs:549-579`).

### 7.3 `crates/frabbit-core/src/latest.rs`

- Constante d'URL après `latest.rs:63` :

```rust
/// Syntherceptor's rolling `snapshots` release. Unlike Surge XT's
/// `Nightly` tag, this one is *cumulative*: every installer ever built
/// stays attached to it, so the asset list must be reduced by maximum
/// version rather than by first match. Build identity lives entirely in
/// the asset filename (`syntherceptor_<Y>.<M>.<D>.<build>.<sha>.exe`);
/// nothing upstream exposes it as a release name or tag.
pub const SYNTHERCEPTOR_SNAPSHOTS_URL: &str =
    "https://api.github.com/repos/jcsteh/syntherceptor/releases/tags/snapshots";
```

- `providers()` (`latest.rs:231-271`) : ajouter la ligne **et passer le
  tableau de `; 7` à `; 8`** — c'est un tableau de taille fixe.
- Parseur, signature imposée `fn(&str, &str) -> Result<Version>`
  (`latest.rs:271`), logique « maximum » du §4, extracteur strict.
- Ne jamais paniquer : `fetch_latest_versions` avale les erreurs
  (`latest.rs:91-93`) mais `fetch_latest_for_package`, utilisée par la GUI,
  les propage (`latest.rs:110-119`). Les régressions 1.0.14 et 1.0.15 du
  changelog viennent exactement de là.

### 7.4 `crates/frabbit-core/src/artifact.rs`

- Dispatch dans `resolve_latest_artifacts` (`artifact.rs:101-118`).
- Dispatch dans `expected_artifact_kind` (`artifact.rs:131-145`) →
  `ArtifactKind::Installer`. **Ne pas l'oublier** : `package_automation_support`
  l'appelle (`operation/mod.rs:304-308`) et, sans entrée, le paquet
  apparaît grisé dans l'assistant sans aucune explication.
- Résolveur calqué sur `resolve_surge_xt_artifact` (`artifact.rs:793-871`)
  mais avec la réduction par maximum, et `architecture: Architecture::Universal`
  dans le descripteur, puisqu'un seul `.exe` couvre tout.

Le fichier caché sera `…/frabbit-cache/syntherceptor/2026.6.25.19.cb5c0899/syntherceptor_2026.6.25.19.cb5c0899.exe`.

`GITHUB_TOKEN` s'applique à `api.github.com` mais pas à l'URL de
téléchargement (`http.rs:15-26`) — comportement normal, deux appels d'API
par exécution.

### 7.5 `crates/frabbit-core/src/operation/syntherceptor.rs` (nouveau)

Calquer sur `operation/surge_xt.rs`, en supprimant tout le volet macOS :
`TITLE`, `automation_support_for` → `AvailableUnattended(VendorInstaller)`
pour `(Installer, Windows)` uniquement, `installer_arguments` → `/S`, pas de
`planned_execution_override`, `verification_paths` et `receipt_paths` du §6.

### 7.6 `crates/frabbit-core/src/operation/mod.rs`

`mod syntherceptor;` (`mod.rs:1-5`), puis les six dispatchs, aux mêmes
emplacements que Surge XT :

- `mod.rs:337` — classe d'automatisation
- `mod.rs:1121-1123` — chemins du reçu
- `mod.rs:1434-1436` — override du plan (non applicable, mais rester cohérent)
- `mod.rs:1462-1464` — arguments d'installateur
- `mod.rs:1636` — chemins de vérification
- `mod.rs:1676` — titre affiché

Plus, spécifiquement pour ce paquet :

- `mod.rs:1398-1417` — `package_requires_elevation` → `true` (§6)
- `mod.rs:1613-1618` — `planned_freshness_paths`, à considérer

### 7.7 `crates/frabbit-ui-wxdragon/src/lib.rs`

L'interface est presque entièrement pilotée par le manifeste. Un seul point
à traiter : Syntherceptor s'installe **hors du dossier REAPER**, donc il doit
rejoindre la liste des paquets marqués indisponibles sur cible portable
(`lib.rs:1310-1329`), aux côtés de `PACKAGE_JAWS_SCRIPTS` et
`PACKAGE_SURGE_XT`, avec l'import correspondant (`lib.rs:31`). Sinon
l'assistant proposera une case à cocher qui installera silencieusement
ailleurs que là où l'utilisateur croit.

Ajouter un test sur le modèle de `portable_target_marks_surge_xt_as_unavailable`
(`lib.rs:4227-4260`).

### 7.8 `locales/en-US/frabbit.ftl` et `locales/fr-FR/frabbit.ftl`

Deux clés par paquet, **dans les deux fichiers** : le test
`embedded_catalogues_define_the_same_message_ids` (`localization.rs:349-381`)
échoue si un identifiant n'existe que d'un côté. Respecter le regroupement
existant (`package-*` ensemble vers la ligne 20, `package-*-description`
ensemble vers la ligne 29).

```
package-syntherceptor = Syntherceptor
package-syntherceptor-description = Syntherceptor is a SAPI 5 voice that speaks through NVDA, so applications relying on SAPI 5 — such as Komplete Kontrol and Surge XT — use your NVDA voice and settings instead of a separate system voice. FRABBIT runs the vendor installer for you.
```

```
package-syntherceptor = Syntherceptor
package-syntherceptor-description = Syntherceptor est une voix SAPI 5 qui parle via NVDA : les applications qui dépendent de SAPI 5 — Komplete Kontrol, Surge XT — utilisent alors votre voix et vos réglages NVDA au lieu d'une voix système distincte. FRABBIT exécute l'installateur amont à votre place.
```

Rappel : **fr-FR est la locale par défaut** (`localization.rs:229` et `:336`).

### 7.9 `CHANGELOG.md` et `Cargo.toml:26`

Section `### Nouveautés` en français, prose longue orientée utilisateur, sur
le modèle de l'entrée 1.0.9 (`CHANGELOG.md:31-49`). Mentionner explicitement
le comportement décrit au §5 pour une installation manuelle préexistante.

L'historique récent est en versions correctives, mais un nouveau paquet
justifie une mineure : **1.0.15 → 1.1.0**. `Cargo.toml:26` est la source de
vérité unique, héritée par tous les crates, et alimente le user-agent HTTP
(`latest.rs:13-17`, `artifact.rs:51-55`).

---

## 8. Tests à écrire

Le dépôt n'utilise **aucune fixture JSON sur disque** : les charges utiles
sont des littéraux `r#"…"#` dans les blocs `#[cfg(test)] mod tests` du
fichier testé. Noms de tests en phrase descriptive, commentaire expliquant
pourquoi l'assertion compte.

- `latest.rs` (bloc `:666-820`) :
  - extraction de version depuis un nom d'asset valide ;
  - **rejet** des noms parasites, sur le modèle de `latest.rs:751-765` ;
  - **le test qui compte** : un payload contenant les huit assets réels
    dans un ordre mélangé, avec assertion que la version retenue est bien
    `2026.6.25.19.cb5c0899` et non le premier élément du tableau ;
  - release sans aucun asset correspondant → `RemoteData`.
- `artifact.rs` (bloc `:1470-1560`) : `expected_artifact_kind`, puis
  résolution sur **le même payload multi-versions**, avec assertion que
  `version` et `url` désignent le même build. C'est le garde-fou du piège
  n°2 (§4).
- `detection.rs` (bloc `:1561-1601`) : injection d'une closure registre stub,
  sur le modèle exact du test Surge XT ; vérifier `installed == true` et
  `version == None`.
- `package.rs` : compte de paquets, bloc d'assertions du manifeste.
- `lib.rs` : indisponibilité sur cible portable.

---

## 9. À valider avant de coder

1. **`/S` fonctionne-t-il réellement ?** Le seul point non mesuré. À tester
   sur une machine de test, parent élevé, en vérifiant les cinq fichiers et
   les deux ruches du token de voix.
2. `Uninstall.exe` accepte-t-il `/S` ? Détermine s'il est possible de
   renseigner `uninstall_steps` plutôt que de le laisser vide.
3. Le sous-dossier `x86` est-il posé même sur une machine où aucun hôte
   32 bits n'est présent ? L'observation actuelle dit oui, mais elle vient
   d'une seule machine — si l'installateur conditionne un composant, la
   conjonction de `verification_paths` (§6) casserait.

---

## 10. Récapitulatif des fichiers touchés

1. `crates/frabbit-core/embedded/packages/builtin-packages.json` — entrée
2. `crates/frabbit-core/src/package.rs` — constante, 2 variantes d'enum, tests
3. `crates/frabbit-core/src/latest.rs` — URL, `providers()` (`; 7` → `; 8`), parseur, tests
4. `crates/frabbit-core/src/artifact.rs` — 2 dispatchs, résolveur, tests
5. `crates/frabbit-core/src/detection.rs` — crochet, constante de clé, tests
6. `crates/frabbit-core/src/operation/syntherceptor.rs` — nouveau module
7. `crates/frabbit-core/src/operation/mod.rs` — `mod` + 6 dispatchs + élévation
8. `crates/frabbit-platform/src/paths.rs` — nouveau `windows_program_files_dir()`
9. `crates/frabbit-ui-wxdragon/src/lib.rs` — import, liste portable, test
10. `locales/en-US/frabbit.ftl` et `locales/fr-FR/frabbit.ftl` — 2 clés chacun
11. `CHANGELOG.md` et `Cargo.toml:26`
