const invoke = window.__TAURI__?.core?.invoke;

const state = {
  apps: [],
};

// Tab switching
document.querySelectorAll(".tab").forEach((btn) => {
  btn.addEventListener("click", () => {
    document.querySelectorAll(".tab").forEach((t) => t.classList.remove("active"));
    document.querySelectorAll(".panel").forEach((p) => p.classList.remove("active"));
    btn.classList.add("active");
    document.getElementById(`tab-${btn.dataset.tab}`).classList.add("active");
  });
});

document.getElementById("btn-close-detail").addEventListener("click", () => {
  document.getElementById("detail-card").classList.add("hidden");
});

document.getElementById("btn-sync").addEventListener("click", async () => {
  const statusEl = document.getElementById("sync-status");
  const btn = document.getElementById("btn-sync");
  if (!invoke) {
    statusEl.textContent = "Preview mode (run inside Tauri)";
    return;
  }
  btn.disabled = true;
  btn.textContent = "Syncing...";
  try {
    const res = await invoke("trigger_sync");
    statusEl.textContent = res.status_message;
    await loadDashboard();
  } catch (err) {
    statusEl.textContent = `Sync error: ${err}`;
  } finally {
    btn.disabled = false;
    btn.textContent = "Sync Now";
  }
});

document.getElementById("btn-save-profile").addEventListener("click", async () => {
  const msg = document.getElementById("profile-saved-msg");
  if (!invoke) {
    msg.textContent = "Preview mode";
    return;
  }
  try {
    const prof = await invoke("save_profile", {
      fullName: document.getElementById("prof-name").value,
      targetRoles: document.getElementById("prof-roles").value,
      resumeText: document.getElementById("prof-resume").value,
      summaryDescription: document.getElementById("prof-summary").value,
    });
    msg.textContent = `Saved (${prof.extracted_skills.length} skills detected)`;
    renderSkills(prof.extracted_skills);
  } catch (err) {
    msg.textContent = `Error: ${err}`;
  }
});

document.getElementById("btn-save-settings").addEventListener("click", async () => {
  const msg = document.getElementById("settings-saved-msg");
  if (!invoke) {
    msg.textContent = "Preview mode";
    return;
  }
  try {
    const s = await invoke("save_settings", {
      gmailAddress: document.getElementById("set-email").value,
      appPassword: document.getElementById("set-password").value || null,
      shareAnonymousData: document.getElementById("set-share").checked,
    });
    document.getElementById("set-password").value = "";
    document.getElementById("pw-status").textContent = s.has_app_password
      ? "App password is saved locally."
      : "No app password saved yet.";
    msg.textContent = "Settings saved.";
    await loadInsights();
  } catch (err) {
    msg.textContent = `Error: ${err}`;
  }
});

function renderSkills(skills) {
  const wrap = document.getElementById("extracted-skills");
  wrap.innerHTML = "";
  (skills || []).forEach((s) => {
    const el = document.createElement("span");
    el.className = "tag";
    el.textContent = s;
    wrap.appendChild(el);
  });
}

function renderApplications(apps) {
  state.apps = apps || [];
  document.getElementById("stat-total").textContent = state.apps.length;
  document.getElementById("stat-interview").textContent = state.apps.filter(
    (a) => a.stage === "Interview" || a.stage === "Offer"
  ).length;
  document.getElementById("stat-rejected").textContent = state.apps.filter(
    (a) => a.stage === "Rejected"
  ).length;

  const avg =
    state.apps.length > 0
      ? Math.round(
          state.apps.reduce((sum, a) => sum + (a.match_score || 0), 0) / state.apps.length
        ) + "%"
      : "—";
  document.getElementById("stat-match").textContent = avg;

  const tbody = document.getElementById("apps-tbody");
  if (state.apps.length === 0) {
    tbody.innerHTML =
      '<tr><td colspan="5" class="empty-cell">No job applications tracked yet. Add your Gmail &amp; App Password in Settings and click <strong>Sync Now</strong>.</td></tr>';
    return;
  }

  tbody.innerHTML = "";
  state.apps.forEach((app) => {
    const tr = document.createElement("tr");
    tr.innerHTML = `
      <td><strong>${escapeHtml(app.company)}</strong></td>
      <td>${escapeHtml(app.role)}</td>
      <td><span class="stage-pill stage-${app.stage}">${escapeHtml(app.stage)}</span></td>
      <td>${Math.round(app.match_score)}%</td>
      <td class="muted">${(app.last_updated || "").slice(0, 10)}</td>
    `;
    tr.addEventListener("click", () => showDetail(app));
    tbody.appendChild(tr);
  });
}

function showDetail(app) {
  document.getElementById("detail-card").classList.remove("hidden");
  document.getElementById("detail-title").textContent = `${app.company} — ${app.role}`;
  document.getElementById("detail-meta").textContent = `Stage: ${app.stage} · From: ${app.source_sender} · Subject: ${app.source_subject}`;

  const rej = document.getElementById("detail-rejection");
  if (app.rejection_reason_hint) {
    rej.classList.remove("hidden");
    rej.textContent = `Likely rejection reason: ${app.rejection_reason_hint}`;
  } else {
    rej.classList.add("hidden");
  }

  document.getElementById("detail-matched").textContent =
    (app.matched_skills || []).join(", ") || "—";
  document.getElementById("detail-missing").textContent =
    (app.missing_skills || []).join(", ") || "—";
  document.getElementById("detail-snippet").textContent = app.source_snippet || "";
}

async function loadInsights() {
  if (!invoke) return;
  const insight = await invoke("get_insights");
  const banner = document.getElementById("insight-banner");
  banner.textContent = insight.message;
}

async function loadDashboard() {
  if (!invoke) return;
  const apps = await invoke("get_applications");
  renderApplications(apps);
  await loadInsights();
}

async function init() {
  if (!invoke) {
    document.getElementById("hw-info").textContent =
      "Running in static preview mode. Build with Tauri (`npm run tauri dev`) to enable hardware detection & Gmail sync.";
    return;
  }

  const hw = await invoke("get_hardware_info");
  document.getElementById("hw-info").textContent =
    `${hw.cpu_brand} · ${hw.total_ram_gb} GB RAM · ${hw.cpu_cores} cores — ${hw.notes}`;

  const settings = await invoke("get_settings");
  document.getElementById("set-email").value = settings.gmail_address || "";
  document.getElementById("set-share").checked = !!settings.share_anonymous_data;
  document.getElementById("pw-status").textContent = settings.has_app_password
    ? "App password is saved locally."
    : "No app password saved yet.";
  document.getElementById("sync-status").textContent =
    settings.last_sync_status || "Auto-sync: 5m";

  const prof = await invoke("get_profile");
  if (prof) {
    document.getElementById("prof-name").value = prof.full_name || "";
    document.getElementById("prof-roles").value = prof.target_roles || "";
    document.getElementById("prof-resume").value = prof.resume_text || "";
    document.getElementById("prof-summary").value = prof.summary_description || "";
    renderSkills(prof.extracted_skills || []);
  }

  await loadDashboard();
}

function escapeHtml(str) {
  return String(str || "")
    .replaceAll("&", "&amp;")
    .replaceAll("<", "&lt;")
    .replaceAll(">", "&gt;");
}

init();
