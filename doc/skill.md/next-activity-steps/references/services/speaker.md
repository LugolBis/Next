# `speaker` — Speaker

Service `speaker` : lit un texte **en anglais** avec le moteur `TextToSpeech` d'Android
(voix de synthèse « Google Traduction »). Suspend jusqu'à la fin de la lecture.

Le moteur TTS est créé paresseusement au premier appel (initialisation asynchrone attendue
proprement → plus d'erreur « TTS non initialisé ») puis libéré via [release].

## Caractéristiques

- **requiresForeground** : non
- **Produit une sortie** : non — laisser `outputVariable` à `null`

## Paramètres

| Paramètre | Type | Obligatoire | Défaut | Description |
|-----------|------|-------------|--------|-------------|
| `text` | STRING | oui | — | Texte à lire ; peut contenir $VARIABLE |
| `speechRate` | DECIMAL | non | `1.0` | Vitesse de lecture (1.0 = normale) |

## Exemple

```json
{
  "id": "<uuid-v4>",
  "serviceId": "speaker",
  "params": {
    "text": "<text>",
    "speechRate": "1.0"
  },
  "outputVariable": null
}
```
