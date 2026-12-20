# `bi` — BI

Service `bi`: stores the chosen variables of the current run in SQLite (the `runs` table).

The `variables_a_stocker` parameter holds variable **names** (`["$T0", "$T_DETECT"]` or
`T0, T_DETECT`): the engine does not substitute them (`variable_list`), and the service reads their
values from the execution context. A run's key is (activity id, run start instant); several `bi`
steps in one execution merge their variables into the same row.

Output: the run's start instant (epoch millis), which is the key of the row written.

## Caractéristiques

- **requiresForeground** : non
- **Produit une sortie** : oui — la stocker via `outputVariable`

## Paramètres

| Paramètre | Type | Obligatoire | Défaut | Description |
|-----------|------|-------------|--------|-------------|
| `variables_a_stocker` | STRING | oui | — | Noms des variables à stocker : ["$T0", "$T_DETECT"] ou T0, T_DETECT *(liste de variables)* |

## Exemple

```json
{
  "id": "<uuid-v4>",
  "serviceId": "bi",
  "params": {
    "variables_a_stocker": "[\"$VAR_1\", \"$VAR_2\"]"
  },
  "outputVariable": "<BI_OUTPUT>"
}
```
