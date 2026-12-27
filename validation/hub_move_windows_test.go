// Compiled inside a disposable copy of the matching CLI by hub_move.py.
package main

import (
	"bytes"
	"crypto/ed25519"
	"crypto/rand"
	"encoding/json"
	"encoding/pem"
	"net/http"
	"net/http/httptest"
	"os"
	"os/exec"
	"path/filepath"
	"strings"
	"sync/atomic"
	"testing"
	"time"

	"github.com/google/uuid"
	"github.com/zxy920319/WuMode-Cli/internal/remote"
)

func TestDeckRestore(t *testing.T) {
	dir := t.TempDir()
	native := uuid.NewString()
	pub, priv, _ := ed25519.GenerateKey(rand.Reader)
	pin := hubAnchor{Key: pub, Project: uuid.New(), Device: uuid.New(), Workspace: uuid.New(), Grant: uuid.New()}
	var taken, reports, leases, vaultChecks atomic.Int32
	endpoint := func(mode string) *httptest.Server {
		server := httptest.NewTLSServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
			setVersionHeader(w.Header(), remote.Version)
			if r.URL.Path == remote.Prefix+"origin-proof" {
				if r.Header.Get("Authorization") != "" || r.Header.Get("Cookie") != "" {
					t.Error("credential before proof")
				}
				var input struct{ Challenge []byte }
				if err := json.NewDecoder(r.Body).Decode(&input); err != nil || len(input.Challenge) != 32 {
					t.Error("invalid challenge")
					return
				}
				message := append([]byte("wumode/origin/v1\x00https://"+r.Host+"\x00"), input.Challenge...)
				json.NewEncoder(w).Encode(map[string]any{"signature": ed25519.Sign(priv, message)})
				return
			}
			if r.URL.Path == remote.Prefix+"vault-check" {
				var selection struct{ Device, Project uuid.UUID }
				if err := json.NewDecoder(r.Body).Decode(&selection); err != nil || selection.Device != pin.Device || selection.Project != pin.Project || mode != "target" {
					t.Error("Vault scope mismatch")
				}
				switch r.Header.Get("Authorization") {
				case "Bearer vault-expired":
					w.WriteHeader(401)
				case "Bearer vault-revoked":
					w.WriteHeader(403)
				case "Bearer vault-existing":
					vaultChecks.Add(1)
					if leases.Load() == 0 {
						w.WriteHeader(503)
						return
					}
					json.NewEncoder(w).Encode(map[string]string{"scope": "vault:manage"})
				default:
					t.Error("another product credential reached Vault")
					w.WriteHeader(403)
				}
				return
			}
			if strings.HasPrefix(r.Header.Get("Authorization"), "Bearer vault-") {
				t.Error("Vault credential used outside product check")
			}
			if strings.HasPrefix(r.URL.Path, "/assistant/v1/") {
				if r.Header.Get("Authorization") != "Bearer "+strings.Repeat("a", 64) || mode != "target" {
					t.Error("wrong assistant binding")
					w.WriteHeader(403)
					return
				}
				var input map[string]any
				json.NewDecoder(r.Body).Decode(&input)
				var res any = map[string]any{}
				switch strings.TrimPrefix(r.URL.Path, "/assistant/v1/") {
				case "projects":
					res = []string{pin.Project.String()}
				case "reconcile":
					res = map[string]any{"generation": 1}
				case "register":
					leases.Add(1)
					res = map[string]any{"leaseId": uuid.NewString(), "generation": 1}
				case "take":
					if taken.Add(1) == 1 {
						res = map[string]any{"reviewId": "one", "snapshot": map[string]any{"Ticket": map[string]any{"Title": "demo"}}}
					} else {
						res = map[string]any{"idle": true}
					}
				case "result":
					if input["reviewId"] != "one" || input["report"] == nil {
						t.Error("invalid review")
					}
					reports.Add(1)
				default:
					t.Error("unexpected operation")
				}
				json.NewEncoder(w).Encode(res)
				return
			}

			a := pin
			data := map[string]any{"instance_key": a.Key, "grant_id": a.Grant, "workspace_id": a.Workspace, "project_id": a.Project, "expires_at": time.Now().Add(time.Hour)}
			data["business_access"] = true
			data["access_pending"] = false
			data["capabilities_version"] = 1
			data["actor_id"] = pin.Grant
			data["protocol_version"] = 1
			data["operations"] = map[string]any{"board.overview": map[string]any{"target": "project", "status": "available", "entry": "overview"}}
			data["ID"] = pin.Project
			data["Name"] = "demo"
			ctx, _ := json.Marshal(data)
			json.NewEncoder(w).Encode(remote.Response{Device: a.Device, Session: uuid.MustParse(native), Context: ctx})
		}))

		t.Cleanup(server.Close)
		return server
	}
	original := endpoint("original")
	next := endpoint("target")
	path := writeDevicePath(writeJoin(dir, "projects", pin.Project.String()))
	p := profile{Token: uuid.NewString(), Project: pin.Project, Origin: original.URL, Roots: pem.EncodeToMemory(&pem.Block{Type: "CERTIFICATE", Bytes: original.Certificate().Raw})}
	if err := save(path, p); err != nil {
		t.Fatal(err)
	}
	var buf bytes.Buffer
	if err := run([]string{"--project", pin.Project.String(), "hub", "remember", original.URL}, dir, native, nil, &buf); err != nil {
		t.Fatal(err)
	}
	original.Close()
	saved, err := os.ReadFile(path)
	if err != nil {
		t.Fatal(err)
	}
	model := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		var body any
		switch r.URL.Path {
		case "/api/tags":
			body = map[string]any{"models": []map[string]any{{"name": "fixture"}}}
		case "/api/chat":
			body = map[string]any{"done": true, "done_reason": "stop", "message": map[string]string{"role": "assistant", "content": "{\"issues\":[],\"evidence\":[\"demo\"],\"impact\":[],\"suggestions\":[],\"unverified\":[]}"}}
		default:
			t.Error("unexpected model route")
		}
		json.NewEncoder(w).Encode(body)
	}))
	defer model.Close()
	der := filepath.Join(dir, "fixture.der")
	if err := os.WriteFile(der, next.Certificate().Raw, 0600); err != nil {
		t.Fatal(err)
	}
	body := []int{}
	for _, v := range saved {
		body = append(body, int(v))
	}
	input, _ := json.Marshal(map[string]any{"model": model.URL, "target": next.URL, "profile": body, "project": map[string]any{"project_id": pin.Project, "workspace_id": pin.Workspace, "device_id": pin.Device, "origin": original.URL, "business_access": true, "access_pending": false, "use_device_flag": false}})
	var fixture map[string]any
	if err = json.Unmarshal(input, &fixture); err != nil {
		t.Fatal(err)
	}
	for _, name := range []string{"existing", "expired", "revoked"} {
		v := p
		v.Native = pin.Device.String()
		v.Project = uuid.Nil
		v.Token = "vault-" + name
		file := filepath.Join(dir, "vault-"+name+".dpapi")
		if err = save(file, v); err != nil {
			t.Fatal(err)
		}
		raw, e := os.ReadFile(file)
		if e != nil {
			t.Fatal(e)
		}
		var data []int
		for _, b := range raw {
			data = append(data, int(b))
		}
		fixture[name] = data
	}
	input, err = json.Marshal(fixture)
	if err != nil {
		t.Fatal(err)
	}
	cmd := exec.Command(os.Getenv("RUST_TEST"), "--ignored", "loopback_move", "--nocapture")
	cmd.Stdin = bytes.NewReader(input)
	cmd.Env = append(os.Environ(), "WUMODE_FIXTURE_DER="+der)
	out, err := cmd.CombinedOutput()
	t.Log(string(out))
	t.Log("registrations", leases.Load(), "takes", taken.Load(), "results", reports.Load())
	t.Log("Vault checks", vaultChecks.Load())
	if err != nil || leases.Load() != 2 || reports.Load() != 1 || taken.Load() != 2 || vaultChecks.Load() < 4 {
		t.Fatal("restore failed", err)
	}
}
