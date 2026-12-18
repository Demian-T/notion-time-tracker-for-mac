# Notion Time Tracker — guide Alex

Une page pour passer du DMG à la première entrée dans Notion, sans Terminal et sans appel avec Demian.

**Produit :** app **barre des menus** (pas d’icône dans le Dock).  
**Auth v1 :** un **jeton d’intégration interne** partagé NC (pas OAuth).  
**Bases à connecter :** uniquement **Time Tracking** et **Projets**.

---

## Ce que Demian vous envoie

1. Le fichier **`Notion Time Tracker.dmg`**
2. Le **jeton** de la connexion Notion interne NC (à coller une fois ; il reste dans le Trousseau macOS)

Demian a déjà créé la connexion et partagé les deux bases avec elle. Vous n’avez pas à créer d’intégration.

---

## 1. Installer

Même séquence que la carte **Lisez-moi** du DMG :

1. Ouvrez le DMG.
2. Glissez **Notion Time Tracker.app** dans **Applications**.
3. **Éjectez** le volume.
4. Lancez l’app **depuis Applications** (Spotlight, Launchpad, ou Finder → Applications).
5. Cherchez l’icône **à droite de la barre des menus** — pas dans le Dock.

Ne lancez pas l’app depuis le volume DMG.

---

## 2. Si macOS refuse d’ouvrir (Gatekeeper)

Signature **ad hoc** (pas encore notarisée). Escalade :

1. **Contrôle-clic** sur l’app dans Applications → **Ouvrir** → **Ouvrir**.
2. En dernier recours, **uniquement** sur la copie dans Applications :

```bash
xattr -dr com.apple.quarantine "/Applications/Notion Time Tracker.app"
```

Puis rouvrez depuis Applications. (OK pour un build interne NC produit par Demian.)

---

## 3. Assistant de première ouverture

Au premier lancement, Réglages s’ouvre en étapes :

| Étape | Ce que vous faites |
| --- | --- |
| **Connecter** | Collez le jeton → Trousseau OK |
| **Bases** | Time Tracking + Projets (souvent préremplies ; sinon collez le lien Notion) |
| **Personnes** | Votre nom affiché + votre identifiant utilisateur Notion |
| **Tester** | Tout vert / avertissements acceptables |
| **Première tâche** | Qui + projet → démarrer ≥ 5 s → arrêter → **Ouvrir dans Notion** |

Raccourci ensuite : **⌥⇧M** pour démarrer / arrêter depuis n’importe où.

---

## 4. Quelles bases partager avec l’intégration

Dans Notion, la connexion interne doit avoir accès à **exactement ces deux bases** (rien de plus) :

| Base | Rôle |
| --- | --- |
| **Time Tracking** | L’app y crée une page par tâche (début / fin, membre, Entry ID) |
| **Projets** | L’app y lit les projets actifs (Statut ≠ Complete) |

Checklist avant de coller le jeton :

- [ ] Time Tracking est partagée avec la connexion
- [ ] Projets est partagée avec la connexion
- [ ] Vous avez le jeton (secret : ne pas le mettre dans un chat public ni une capture)

Si Demian a déjà partagé les bases, vous n’avez qu’à coller le jeton.

---

## 5. C’est bon quand…

- L’icône est dans la barre des menus après un redémarrage de l’app  
- Une page apparaît dans Time Tracking après la première tâche  
- Le jeton n’est plus demandé (Trousseau)

En cas de blocage : confirmez que vous lancez depuis **Applications**, puis la voie Contrôle-clic. Demian pour rotation du jeton ou partage des bases.

---

## English (short)

1. Drag the app to **Applications**, eject the DMG, open from Applications — look in the **menu bar**, not the Dock.  
2. If blocked: **Control-click → Open → Open**; last resort: clear quarantine on the Applications copy only (command above).  
3. Paste the shared **internal integration token**; only **Time Tracking** + **Projects** must be shared with that connection.  
4. Finish the wizard and log one ≥5 s task; open the Notion page to confirm.

---

## Sync note (packaging)

Wording aligned with `scripts/macos/Lisez-moi.txt` (Gatekeeper card in the DMG). If the branded DMG card text changes, update this page and the root README Gatekeeper section together.
