# pip install pyjwt cryptography
import json, time, base64, hmac, hashlib
import jwt
from cryptography.hazmat.primitives.asymmetric import rsa
from cryptography.hazmat.primitives import serialization
from jwt.algorithms import RSAAlgorithm

ISS, AUD = "https://idp.test/realms/bank", "mt2mx"
key = rsa.generate_private_key(public_exponent=65537, key_size=2048)
other = rsa.generate_private_key(public_exponent=65537, key_size=2048)

# JWKS publié : à pointer avec auth.jwt.jwks_file
jwk = json.loads(RSAAlgorithm.to_jwk(key.public_key()))
jwk.update(kid="k1", use="sig", alg="RS256")
json.dump({"keys": [jwk]}, open("jwks.json", "w"), indent=2)

def claims(**over):
    now = int(time.time())
    c = {"iss": ISS, "aud": AUD, "exp": now + 600, "nbf": now - 5,
         "azp": "banque-a", "realm_access": {"roles": ["mt2mx-convert"]}}
    c.update(over)
    return {k: v for k, v in c.items() if v is not None}  # None = claim absente

def tok(signing_key=key, kid="k1", **over):
    return jwt.encode(claims(**over), signing_key, algorithm="RS256", headers={"kid": kid})

def b64(b): return base64.urlsafe_b64encode(b).rstrip(b"=").decode()

def forged(alg, secret=b""):
    h = b64(json.dumps({"alg": alg, "typ": "JWT", "kid": "k1"}).encode())
    p = b64(json.dumps(claims()).encode())
    sig = b"" if alg == "none" else hmac.new(secret, f"{h}.{p}".encode(), hashlib.sha256).digest()
    return f"{h}.{p}.{b64(sig)}"

pub_pem = key.public_key().public_bytes(
    serialization.Encoding.PEM, serialization.PublicFormat.SubjectPublicKeyInfo)

T, A = "/api/transform", "/admin/reload-workflows"
cases = {  # nom: (jeton, route, statut attendu)
    "valid_convert": (tok(), T, 200),
    "valid_convert_on_admin": (tok(), A, 403),
    "valid_admin_on_admin": (tok(azp="ops-interne", realm_access={"roles": ["mt2mx-admin"]}), A, 200),
    "client_b": (tok(azp="banque-b"), T, 200),
    "expired": (tok(exp=int(time.time()) - 3600), T, 401),
    "bad_issuer": (tok(iss="https://evil.example"), T, 401),
    "bad_audience": (tok(aud="other"), T, 401),
    "no_exp": (tok(exp=None), T, 401),
    "no_client_id": (tok(azp=None), T, 401),
    "bad_signature": (tok(signing_key=other), T, 401),
    "unknown_kid": (tok(kid="zzz"), T, 401),
    "alg_none": (forged("none"), T, 401),
    "alg_hs256_with_public_key": (forged("HS256", pub_pem), T, 401),
}
json.dump({k: {"token": t, "route": r, "expected_status": c} for k, (t, r, c) in cases.items()},
          open("tokens.json", "w"), indent=2)
print("jwks.json et tokens.json générés :", len(cases), "cas")
