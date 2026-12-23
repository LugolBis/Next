# `listener` — Listener

Service `listener`: listens to the microphone until it hears a keyword ("next" by default) and
returns the detection's timestamp as its **output** (Europe/Paris by default): name the output
variable (e.g. `T_DETECT`) to use it afterwards.

**Background.** This service declares `requires_foreground`, so any activity holding it runs under a
platform background session. On Android that is a foreground service of type `microphone`, with a
persistent notification and a wake lock, and the listening carries on with the screen off or locked.
In the web build it is the screen wake lock, which only holds while the page is in front.

**Offline in the Android app.** There, recognition runs entirely on the device through the
open-source engine compiled into the app (Vosk), on a per-language model Next installs on request:
no proprietary speech service, and no network call while listening. When the language pack is
missing, saving the activity in the editor offers to download it
(`NextService::optional_downloads`).

**Not offline in the web build.** A browser has no engine Next could ship, so there the service
uses the browser's own recognizer — which, in Safari and in Chrome, sends the audio to the
vendor's servers. The service works the same way and takes the same parameters; what changes is
that it needs a connection and that the voice leaves the device. The README's "iOS" section says
so plainly, and there is nothing to download: every language the browser accepts reads as ready.

Precision: the timestamp is taken the moment the word shows up in a transcript, partial or final. It
follows the pronunciation with the engine's latency (a few hundred milliseconds); it does not mark
the acoustic start of the word.

Note for activities saved by the Kotlin version: the old `engine` and `preferOffline` parameters
selected between Android recognizers and no longer apply, since recognition is always local. They
are ignored, and the rest of the step is read as before.

## Caractéristiques

- **requiresForeground** : oui
- **Permissions** : `android.permission.RECORD_AUDIO`
- **Produit une sortie** : oui — la stocker via `outputVariable`

## Paramètres

| Paramètre | Type | Obligatoire | Défaut | Description |
|-----------|------|-------------|--------|-------------|
| `keyword` | STRING | non | `next` | Mot à détecter |
| `language` | STRING | non | `en-US` | Langue de reconnaissance (ex. en-US, fr-FR) ; le pack hors-ligne est téléchargé depuis l'éditeur |
| `timeoutSeconds` | INT | non | `0` | Abandon après N secondes (0 = attendre indéfiniment) |
| `format` | STRING | non | `ISO` | Format du timestamp : ISO (2026-11-28T14:03:12.345+01:00) ou EPOCH_MILLIS |
| `zone` | STRING | non | `Europe/Paris` | Fuseau horaire (Europe/Paris, UTC, …) ; sans effet pour EPOCH_MILLIS |

## Exemple

```json
{
  "id": "<uuid-v4>",
  "serviceId": "listener",
  "params": {
    "keyword": "next",
    "language": "en-US",
    "timeoutSeconds": "0",
    "format": "ISO",
    "zone": "Europe/Paris"
  },
  "outputVariable": "<LISTENER_OUTPUT>"
}
```
