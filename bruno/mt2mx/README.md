# Collection Bruno MT2MX

Cette collection couvre les modes `api_key`, `jwt`, les routes protégées/publiques et l’isolation GraphQL.

## Prérequis

1. Démarrer mt2mx sur `http://localhost:3000`.
2. Sélectionner l’environnement `local`.
3. Adapter les variables API-key de l’environnement à celles configurées dans `mt2mx.config.json`.

## Tests API-key

Le dossier `01-api` reprend le flux décrit dans `test/test_scenarios.py` :

- génération `/api/generate` avec `MT103` / `standard` ;
- validation `/api/validate` ;
- transformation `/api/transform` ;
- contrôle des rôles convert/admin.

## Tests JWT

Le dossier `02-jwt` nécessite que `auth.mode` soit `jwt` et que les variables suivantes contiennent des jetons valides pour la paire de clés configurée :

- `jwtConvert` ;
- `jwtAdmin` ;
- `jwtAuditA` ;
- `jwtAuditB` ;
- `jwtUnmappedRole` pour vérifier une identité valide sans rôle mt2mx (403) ;
- `jwtRotatedKey` pour vérifier l’ajout contrôlé d’une nouvelle clé JWKS.

Les jetons négatifs peuvent être générés avec les clés locales utilisées dans les tests Rust ou une paire de test dédiée. Ils doivent être affectés aux variables `jwtExpired`, `jwtWrongIssuer`, `jwtWrongAudience`, `jwtAlteredSignature`, `jwtUnknownKid`, `jwtMissingExp`, `jwtMissingClient`, `jwtNoneAlgorithm` et `jwtHS256`.

Tous les jetons invalides doivent répondre avec le même corps 401 générique et l’en-tête `WWW-Authenticate: Bearer`.

## Tests GraphQL

Le dossier `03-graphql` vérifie l’accès audit et l’isolation par `client_id` pour les clients A/B. Avec un stockage MongoDB configuré, les deux requêtes doivent retourner uniquement les enregistrements du client correspondant.
