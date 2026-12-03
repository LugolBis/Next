# `bi` — BI

Service `bi` : persiste dans SQLite (table `runs`) les variables choisies pour le run courant.

Le paramètre `variables_a_stocker` contient des **noms** de variables (`["$T0", "$T_DETECT"]` ou
`T0, T_DETECT`) : l'engine ne les substitue pas (`variableList = true`) ; le service lit leurs valeurs
dans le contexte d'exécution. La clé du run est `(id de l'activity, instant de démarrage du run)` ;
plusieurs étapes `bi` dans une même exécution fusionnent leurs variables dans la même ligne.

Sortie : l'instant de démarrage du run (epoch millis), clé de la ligne enregistrée.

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
