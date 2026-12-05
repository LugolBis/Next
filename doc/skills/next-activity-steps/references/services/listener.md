# `listener` — Listener

Service `listener` : écoute le micro jusqu'à entendre un mot-clé (par défaut « next ») et renvoie en
**output** le timestamp de la détection (heure Europe/Paris par défaut) : nommez la variable de sortie
(ex. `T_DETECT`) pour l'exploiter ensuite.

**Arrière-plan** : ce service déclare `requiresForeground = true` ; toute activity qui le contient est
exécutée sous le Foreground Service `run/RunForegroundService` (type `microphone`, notification
persistante, wake lock partiel) et continue donc écran éteint/verrouillé.

Précision : le timestamp est pris dans le callback de `SpeechRecognizer` au moment où le mot apparaît
dans les résultats (partiels ou finaux). Il suit la prononciation avec la latence du moteur de
reconnaissance (quelques centaines de ms), il ne marque pas le début acoustique du mot.

**Pack de langue** : la reconnaissance hors-ligne exige le pack de la langue. À l'enregistrement d'une activity, ce
service propose de le télécharger s'il manque ([optionalDownloads] → pop-up de l'éditeur) ; le téléchargement se
fait par [downloadLanguagePack] (Android 14+).

Utilisable aussi en code Kotlin : [detections] émet à **chaque** détection.
Limite connue : certains appareils jouent un bip à chaque redémarrage du recognizer.

## Caractéristiques

- **requiresForeground** : oui
- **Permissions Android** : `android.permission.RECORD_AUDIO`
- **Produit une sortie** : oui — la stocker via `outputVariable`

## Paramètres

| Paramètre | Type | Obligatoire | Défaut | Description |
|-----------|------|-------------|--------|-------------|
| `keyword` | STRING | non | `next` | Mot à détecter |
| `language` | STRING | non | `en-US` | Langue de reconnaissance (ex. en-US, fr-FR) |
| `timeoutSeconds` | INT | non | `0` | Abandon après N secondes (0 = attendre indéfiniment) |
| `preferOffline` | BOOLEAN | non | `false` | Préférer la reconnaissance hors-ligne si disponible |

## Exemple

```json
{
  "id": "<uuid-v4>",
  "serviceId": "listener",
  "params": {
    "keyword": "next",
    "language": "en-US",
    "timeoutSeconds": "0",
    "preferOffline": "false"
  },
  "outputVariable": "<LISTENER_OUTPUT>"
}
```
