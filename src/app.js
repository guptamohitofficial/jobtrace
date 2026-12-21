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
  if (!invoke) return;

  btn.disabled = true;
  btn.textContent = "Syncing...";
  try {
    const res = await invoke("trigger_sync");
    statusEl.textContent = res.status_message;
    await loadDashboard();
    await loadGmailAccounts();
  } catch (err) {
    statusEl.textContent = `${err}`;
  } finally {
    btn.disabled = false;
    btn.textContent = "Sync Now";
  }
});

document.getElementById("btn-save-profile").addEventListener("click", async () => {
  const msg = document.getElementById("profile-saved-msg");
  if (!invoke) return;

  try {
    const prof = await invoke("save_profile", {
      fullName: document.getElementById("prof-name").value,
      targetRoles: document.getElementById("prof-roles").value,
      resumeText: document.getElementById("prof-resume").value,
      summaryDescription: document.getElementById("prof-summary").value,
    });
    msg.textContent = `Saved (${prof.extracted_skills.length} skills found)`;
    renderSkills(prof.extracted_skills);
  } catch (err) {
    msg.textContent = `Could not save: ${err}`;
  }
});

document.getElementById("btn-add-account").addEventListener("click", async () => {
  const msg = document.getElementById("account-msg");
  const emailInput = document.getElementById("new-email");
  const pwInput = document.getElementById("new-password");
  if (!invoke) return;

  msg.textContent = "";
  try {
    const accounts = await invoke("add_gmail_account", {
      gmailAddress: emailInput.value,
      appPassword: pwInput.value,
    });
    emailInput.value = "";
    pwInput.value = "";
    msg.textContent = "Gmail account added.";
    renderGmailAccounts(accounts);
  } catch (err) {
    msg.textContent = `${err}`;
  }
});

document.getElementById("btn-delete-model").addEventListener("click", async () => {
  if (!invoke) return;
  try {
    const status = await invoke("delete_decision_model");
    renderModelStatus(status);
  } catch (err) {
    document.getElementById("model-note").textContent = `Could not delete model: ${err}`;
  }
});

document.getElementById("btn-reinstall-model").addEventListener("click", async () => {
  if (!invoke) return;
  try {
    const status = await invoke("reinstall_decision_model");
    renderModelStatus(status);
  } catch (err) {
    document.getElementById("model-note").textContent = `Could not reinstall model: ${err}`;
  }
});

document.getElementById("set-share").addEventListener("change", async (e) => {
  const msg = document.getElementById("settings-saved-msg");
  if (!invoke) return;
  try {
    await invoke("save_settings", {
      shareAnonymousData: e.target.checked,
    });
    msg.textContent = e.target.checked
      ? "Anonymous community insights enabled."
      : "Anonymous community insights disabled. Everything stays 100% offline.";
    await loadInsights();
  } catch (err) {
    msg.textContent = `Could not update setting: ${err}`;
  }
});

function renderGmailAccounts(accounts) {
  const wrap = document.getElementById("accounts-list");
  wrap.innerHTML = "";
  if (!accounts || accounts.length === 0) {
    wrap.innerHTML =
      '<p class="muted">No Gmail accounts added yet. Add one below to start tracking your job emails.</p>';
    return;
  }

  accounts.forEach((acc) => {
    const row = document.createElement("div");
    row.className = "account-row";
    row.innerHTML = `
      <div class="account-info">
        <strong>${escapeHtml(acc.email)}</strong>
        <span class="muted">${escapeHtml(acc.last_sync_status || "Ready to sync")}</span>
      </div>
      <button class="btn-danger-ghost" data-id="${escapeHtml(acc.id)}">Remove</button>
    `;
    row.querySelector("button").addEventListener("click", async () => {
      if (!invoke) return;
      const updated = await invoke("remove_gmail_account", { accountId: acc.id });
      renderGmailAccounts(updated);
    });
    wrap.appendChild(row);
  });
}

function renderModelStatus(status) {
  document.getElementById("model-name").textContent = status.model_name;
  document.getElementById("model-desc").textContent = status.description;
  document.getElementById("model-note").textContent = status.storage_note;

  const badge = document.getElementById("model-badge");
  const deleteBtn = document.getElementById("btn-delete-model");
  const reinstallBtn = document.getElementById("btn-reinstall-model");

  if (status.installed) {
    badge.textContent = "Installed & Active";
    badge.classList.remove("removed");
    deleteBtn.classList.remove("hidden");
    reinstallBtn.classList.add("hidden");
  } else {
    badge.textContent = "Removed";
    badge.classList.add("removed");
    deleteBtn.classList.add("hidden");
    reinstallBtn.classList.remove("hidden");
  }
}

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
      '<tr><td colspan="5" class="empty-cell">No job applications tracked yet. Add a Gmail account in <strong>Settings</strong> and click <strong>Sync Now</strong>.</td></tr>';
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
    rej.textContent = `Possible reason: ${app.rejection_reason_hint}`;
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

async function loadGmailAccounts() {
  if (!invoke) return;
  const accounts = await invoke("get_gmail_accounts");
  renderGmailAccounts(accounts);
}

async function loadDashboard() {
  if (!invoke) return;
  const apps = await invoke("get_applications");
  renderApplications(apps);
  await loadInsights();
}

async function init() {
  if (!invoke) return;

  const modelStatus = await invoke("get_decision_model_status");
  renderModelStatus(modelStatus);

  const settings = await invoke("get_settings");
  document.getElementById("set-share").checked = settings.share_anonymous_data !== false;
  document.getElementById("sync-status").textContent =
    settings.last_sync_status || "Auto-checks every 5m";

  await loadGmailAccounts();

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

const TOUR_STEPS = [
  {
    showLogo: true,
    title: "Welcome to JobTrace",
    lead: "Local AI that tracks your job applications and helps you see why you didn't get a reply or weren't selected.",
    points: [
      "Tracks applications, interviews, and rejections from your inbox.",
      "Compares each role against your resume to spot missing skills.",
      "Runs on your computer with zero cloud AI."
    ]
  },
  {
    showLogo: false,
    title: "Your Privacy Comes First",
    lead: "Everything stays on your computer. Your personal info is never sent anywhere.",
    points: [
      "Connects directly from your device to your Gmail accounts.",
      "Your emails, resume, and App Passwords stay saved only on this computer.",
      "Control your decision model and sharing preferences anytime in Settings."
    ]
  },
  {
    showLogo: false,
    title: "Getting Started",
    lead: "Three steps to set up:",
    points: [
      "Settings: Add one or more Gmail accounts with a Google App Password.",
      "Resume: Paste your resume so JobTrace can score skill matches.",
      "Applications: Click Sync Now (or let it check every 5 minutes)."
    ]
  }
];

let tourIndex = 0;

function renderTourStep() {
  const step = TOUR_STEPS[tourIndex];
  document.getElementById("tour-logo-wrap").classList.toggle("hidden", !step.showLogo);
  document.getElementById("tour-step-badge").textContent = `${tourIndex + 1} / ${TOUR_STEPS.length}`;
  document.getElementById("tour-title").textContent = step.title;
  document.getElementById("tour-lead").textContent = step.lead;

  const pointsEl = document.getElementById("tour-points");
  pointsEl.innerHTML = "";
  step.points.forEach((pt) => {
    const li = document.createElement("li");
    li.textContent = pt;
    pointsEl.appendChild(li);
  });

  document.getElementById("tour-prev").classList.toggle("hidden", tourIndex === 0);
  document.getElementById("tour-next").textContent =
    tourIndex === TOUR_STEPS.length - 1 ? "Done" : "Next";
}

function openTour() {
  tourIndex = 0;
  renderTourStep();
  document.getElementById("tour-overlay").classList.remove("hidden");
}

function closeTour() {
  document.getElementById("tour-overlay").classList.add("hidden");
  try {
    localStorage.setItem("jobtrace_tour_done", "1");
  } catch (_) {}
}

document.getElementById("btn-tour").addEventListener("click", openTour);
document.getElementById("tour-skip").addEventListener("click", closeTour);
document.getElementById("tour-prev").addEventListener("click", () => {
  if (tourIndex > 0) {
    tourIndex -= 1;
    renderTourStep();
  }
});
document.getElementById("tour-next").addEventListener("click", () => {
  if (tourIndex < TOUR_STEPS.length - 1) {
    tourIndex += 1;
    renderTourStep();
  } else {
    closeTour();
  }
});

init();

try {
  if (!localStorage.getItem("jobtrace_tour_done")) {
    openTour();
  }
} catch (_) {
  openTour();
}
