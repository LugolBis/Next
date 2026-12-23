# `clock` — Clock

Service `clock`: returns the current instant as its **output**. Name the step's output variable
(e.g. `T0`) to reuse it afterwards (`$T0`, the `bi` service, dashboards...).

Parameters: `format` (`ISO` by default, or `EPOCH_MILLIS`) and `zone` (`Europe/Paris` by default,
`UTC`...).

## Caractéristiques

- **requiresForeground** : non
- **Produit une sortie** : oui — la stocker via `outputVariable`

## Paramètres

| Paramètre | Type | Obligatoire | Défaut | Description |
|-----------|------|-------------|--------|-------------|
| `format` | STRING | non | `ISO` | Format du timestamp : ISO (2026-11-28T14:03:12.345+01:00) ou EPOCH_MILLIS |
| `zone` | STRING | non | `Europe/Paris` | Fuseau horaire (Europe/Paris, UTC, …) ; sans effet pour EPOCH_MILLIS |

## Exemple

```json
{
  "id": "<uuid-v4>",
  "serviceId": "clock",
  "params": {
    "format": "ISO",
    "zone": "Europe/Paris"
  },
  "outputVariable": "<CLOCK_OUTPUT>"
}
```
