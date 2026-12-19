"""Nachbildung eines lokalen Modellservers für den Handtest (SRCH-005, ADR-0042). Kein echtes Modell:
Antwortet auf /v1/models und /v1/chat/completions mit festen Antworten, ausschliesslich auf 127.0.0.1.

Start:  python -I tests/reference/ai/fake_model_server.py [Port]      (Standard 11434; Beenden mit Ctrl+C)

Die Antwort hängt vom Wunsch ab:
  enthält «Vollmond»   -> Mond, mindestens 98 %, blaue Stunde, Ziel «Eiger», Winter 2027, dazu ein ungültiger Wert und ein
                          verbotenes Feld (azimuthDeg), die die App verwerfen muss
  enthält «Sonne»      -> Sonne, goldene Stunde, Ziel «Matterhorn» (gibt es im Beispielprojekt nicht), Zeitraum rückwärts
  sonst                -> nichts Verwertbares ausser «unclear»
"""
import json
import sys
from http.server import BaseHTTPRequestHandler, HTTPServer

REPLIES = {
    "vollmond": {
        "body": "moon", "mode": "DATES", "target": "Eiger", "startDate": "2027-01-01", "endDate": "2027-03-31",
        "minIlluminationPct": 98, "sunRange": "BLUE", "composition": "ON_TOP", "maxResults": 500,
        "azimuthDeg": 271.4, "unclear": ["Uhrzeit nicht genannt"],
    },
    "sonne": {
        "body": "sun", "target": "Matterhorn", "sunRange": "GOLDEN", "startDate": "2027-06-01", "endDate": "2027-05-01",
        "minIlluminationPct": 90,
    },
}


class Handler(BaseHTTPRequestHandler):
    def _send(self, obj, status=200):
        data = json.dumps(obj).encode("utf-8")
        self.send_response(status)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(data)))
        self.end_headers()
        self.wfile.write(data)

    def do_GET(self):
        if self.path == "/v1/models":
            self._send({"data": [{"id": "test-modell"}, {"id": "zweites-modell"}]})
        else:
            self._send({"error": "nicht gefunden"}, 404)

    def do_POST(self):
        length = int(self.headers.get("Content-Length", "0"))
        body = json.loads(self.rfile.read(length) or b"{}")
        if self.path != "/v1/chat/completions":
            return self._send({"error": "nicht gefunden"}, 404)
        user = json.loads(body["messages"][1]["content"])
        wish = user["wunsch"].lower()
        print("Anfrage:", json.dumps(user, ensure_ascii=False), flush=True)
        reply = next((r for k, r in REPLIES.items() if k in wish), {"unclear": ["Wunsch zu allgemein"]})
        self._send({"choices": [{"message": {"role": "assistant", "content": json.dumps(reply)}}]})

    def log_message(self, *args):
        pass


if __name__ == "__main__":
    port = int(sys.argv[1]) if len(sys.argv) > 1 else 11434
    print(f"Nachbildung des Modellservers auf http://127.0.0.1:{port} (Ctrl+C beendet)", flush=True)
    HTTPServer(("127.0.0.1", port), Handler).serve_forever()
