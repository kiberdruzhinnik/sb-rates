const invoke = window.__TAURI__?.core?.invoke?.bind(window.__TAURI__.core);

const elements = {
  amount: document.querySelector("#amount-usd"),
  balance: document.querySelector("#balance-byn"),
  amountError: document.querySelector("#amount-error"),
  balanceError: document.querySelector("#balance-error"),
  usdRate: document.querySelector("#usd-rate"),
  rubRate: document.querySelector("#rub-rate"),
  usdRateError: document.querySelector("#usd-rate-error"),
  rubRateError: document.querySelector("#rub-rate-error"),
  sourceBadge: document.querySelector("#source-badge"),
  staleNote: document.querySelector("#stale-note"),
  refreshButton: document.querySelector("#refresh-button"),
  wholeRub: document.querySelector("#whole-rub-result"),
  purchaseCost: document.querySelector("#purchase-cost-result"),
  requiredByn: document.querySelector("#required-byn-result"),
  minimumRub: document.querySelector("#minimum-rub-result"),
  resultNote: document.querySelector("#result-note"),
  copyButton: document.querySelector("#copy-button"),
  bankUpdatedAt: document.querySelector("#bank-updated-at"),
  retrievedAt: document.querySelector("#retrieved-at"),
  statusMessage: document.querySelector("#status-message"),
  officialLink: document.querySelector("#official-rates-link"),
};

let rateSource = "unavailable";
let ratesStale = false;
let validResult = null;
let calculationSequence = 0;
let saveTimer = null;
let refreshRunning = false;
let closeInProgress = false;

function normalizedText(value) {
  return value.trim().replaceAll(",", ".");
}

function validateInput(input, errorElement, name, { positive = false } = {}) {
  const raw = input.value.trim();
  if (raw === "" || raw === "." || raw === ",") {
    setFieldError(input, errorElement, "");
    return { value: null, empty: true };
  }
  const value = normalizedText(raw);
  if (!/^\d+(?:\.\d*)?$/.test(value)) {
    setFieldError(input, errorElement, `${name} must be a non-negative number.`);
    return { value: null, empty: false };
  }
  if (positive && /^0*(?:\.0*)?$/.test(value)) {
    setFieldError(input, errorElement, `${name} must be greater than zero.`);
    return { value: null, empty: false };
  }
  setFieldError(input, errorElement, "");
  return { value, empty: false };
}

function setFieldError(input, errorElement, message) {
  errorElement.textContent = message;
  if (message) input.setAttribute("aria-invalid", "true");
  else input.removeAttribute("aria-invalid");
}

function setStatus(message = "", kind = "info") {
  elements.statusMessage.textContent = message;
  elements.statusMessage.dataset.kind = kind;
}

function formatDigits(value) {
  const [whole, fraction] = String(value).split(".");
  const grouped = whole.replace(/\B(?=(\d{3})+(?!\d))/g, ",");
  return fraction === undefined ? grouped : `${grouped}.${fraction}`;
}

function setUnavailable(note) {
  validResult = null;
  elements.wholeRub.textContent = "—";
  elements.purchaseCost.textContent = "— BYN";
  elements.requiredByn.textContent = "— BYN";
  elements.minimumRub.textContent = "— RUB";
  elements.copyButton.disabled = true;
  elements.resultNote.textContent = note;
}

function renderSource() {
  const labels = {
    official: ["Official rates", "source-official"],
    cached: ["Cached rates", "source-cached"],
    manual: ["Manual rates", "source-manual"],
    unavailable: ["Rates unavailable", "source-unavailable"],
  };
  const [label, className] = labels[rateSource];
  elements.sourceBadge.textContent = label;
  elements.sourceBadge.className = `source-badge ${className}`;
  elements.staleNote.hidden = !(rateSource === "official" && ratesStale);
}

function updateTimestamps(rates) {
  elements.bankUpdatedAt.textContent = rates.published_at || "—";
  elements.retrievedAt.textContent = rates.retrieved_at || "—";
}

function applyOfficialRates(rates, source) {
  elements.usdRate.value = rates.usd_sell_per_unit;
  elements.rubRate.value = rates.rub_buy_per_unit;
  elements.usdRate.placeholder = "Unavailable";
  elements.rubRate.placeholder = "Unavailable";
  updateTimestamps(rates);
  rateSource = source;
  ratesStale = false;
  renderSource();
}

function hasUsableRates() {
  const usd = validateInput(elements.usdRate, elements.usdRateError, "USD rate", { positive: true });
  const rub = validateInput(elements.rubRate, elements.rubRateError, "RUB rate", { positive: true });
  return usd.value && rub.value ? { usd: usd.value, rub: rub.value } : null;
}

async function recalculate() {
  const sequence = ++calculationSequence;
  const amount = validateInput(elements.amount, elements.amountError, "Purchase amount");
  const balance = validateInput(elements.balance, elements.balanceError, "Card balance");
  const exchangeRates = hasUsableRates();

  if (amount.empty || balance.empty) {
    setUnavailable("Enter a purchase amount and card balance.");
    return;
  }
  if (!amount.value || !balance.value) {
    setUnavailable("Correct the highlighted values to calculate a top-up.");
    return;
  }
  if (!exchangeRates) {
    setUnavailable("Load official rates or enter both rates manually.");
    return;
  }
  if (!invoke) {
    setUnavailable("The native calculator is unavailable.");
    return;
  }

  try {
    const result = await invoke("calculate_topup", {
      request: {
        amount_usd: amount.value,
        balance_byn: balance.value,
        rate_usd_byn: exchangeRates.usd,
        rate_rub_byn: exchangeRates.rub,
      },
    });
    if (sequence !== calculationSequence) return;
    validResult = result;
    elements.wholeRub.textContent = formatDigits(result.required_whole_rub);
    elements.purchaseCost.textContent = `${formatDigits(result.purchase_cost_byn)} BYN`;
    elements.requiredByn.textContent = `${formatDigits(result.required_byn)} BYN`;
    elements.minimumRub.textContent = `${formatDigits(result.required_rub)} RUB`;
    elements.copyButton.disabled = false;
    elements.resultNote.textContent = rateSource === "manual"
      ? "Estimate uses your manually entered rates."
      : rateSource === "cached"
        ? "Estimate uses rates saved from the previous session."
        : ratesStale
          ? "Estimate uses the last successful official rates."
          : "Rounded up to help cover the card purchase.";
  } catch (error) {
    if (sequence !== calculationSequence) return;
    setUnavailable(errorMessage(error));
  }
}

function errorDetails(error) {
  if (error && typeof error === "object") return error;
  if (typeof error === "string") {
    try { return JSON.parse(error); } catch { return { message: error }; }
  }
  return { message: "An unexpected error occurred." };
}

function errorMessage(error) {
  const details = errorDetails(error);
  return details.message || String(error);
}

async function refreshRates() {
  if (refreshRunning || !invoke) return;
  refreshRunning = true;
  elements.refreshButton.disabled = true;
  elements.refreshButton.setAttribute("aria-busy", "true");
  setStatus("Refreshing StatusBank card rates…");
  try {
    const rates = await invoke("fetch_exchange_rates");
    applyOfficialRates(rates, "official");
    setStatus("Official card rates updated.");
    await recalculate();
  } catch (error) {
    const details = errorDetails(error);
    if (details.code !== "refresh_in_progress") {
      ratesStale = rateSource === "official";
      renderSource();
      setStatus(`Rate refresh failed: ${errorMessage(error)}`, "error");
      if (rateSource === "unavailable") {
        setUnavailable("Rates are unavailable. Try again or enter both rates manually.");
      } else {
        await recalculate();
      }
    }
  } finally {
    refreshRunning = false;
    elements.refreshButton.disabled = false;
    elements.refreshButton.setAttribute("aria-busy", "false");
  }
}

function saveInputs() {
  if (!invoke) return Promise.resolve();
  return invoke("save_state", {
    request: {
      amount_usd: elements.amount.value,
      balance_byn: elements.balance.value,
    },
  }).catch((error) => {
    setStatus(`Could not save local inputs: ${errorMessage(error)}`, "error");
  });
}

function scheduleSave() {
  clearTimeout(saveTimer);
  saveTimer = setTimeout(() => { void saveInputs(); }, 300);
}

async function copyResult() {
  if (!validResult) return;
  const text = validResult.required_whole_rub;
  try {
    await navigator.clipboard.writeText(text);
  } catch {
    const temporary = document.createElement("textarea");
    temporary.value = text;
    temporary.setAttribute("readonly", "");
    temporary.style.position = "fixed";
    temporary.style.opacity = "0";
    document.body.append(temporary);
    temporary.select();
    const copied = document.execCommand("copy");
    temporary.remove();
    if (!copied) {
      setStatus("Could not copy the amount. Select and copy it manually.", "error");
      return;
    }
  }
  setStatus(`Copied ${text} RUB.`);
}

function bindInteractions() {
  for (const input of [elements.amount, elements.balance]) {
    input.addEventListener("input", () => {
      void recalculate();
      scheduleSave();
    });
  }
  for (const input of [elements.usdRate, elements.rubRate]) {
    input.addEventListener("input", () => {
      rateSource = "manual";
      ratesStale = false;
      renderSource();
      void recalculate();
    });
  }
  elements.refreshButton.addEventListener("click", () => { void refreshRates(); });
  elements.copyButton.addEventListener("click", () => { void copyResult(); });
  elements.officialLink.addEventListener("click", async (event) => {
    event.preventDefault();
    try {
      await invoke("open_official_rates_page");
    } catch (error) {
      setStatus(`Could not open StatusBank rates: ${errorMessage(error)}`, "error");
    }
  });
  window.addEventListener("beforeunload", () => { void saveInputs(); });
}

async function restoreStateAndRefresh() {
  bindInteractions();
  if (!invoke) {
    setStatus("The native calculator is unavailable.", "error");
    setUnavailable("Start this app in its Tauri desktop window.");
    return;
  }

  try {
    const saved = await invoke("load_saved_state");
    if (saved.amount_usd !== null && saved.amount_usd !== undefined) elements.amount.value = saved.amount_usd;
    if (saved.balance_byn !== null && saved.balance_byn !== undefined) elements.balance.value = saved.balance_byn;
    if (saved.last_official_rates) {
      applyOfficialRates(saved.last_official_rates, "cached");
      await recalculate();
    } else {
      renderSource();
      setUnavailable("No saved rates yet. Loading official rates…");
    }
  } catch (error) {
    renderSource();
    setUnavailable("Saved state could not be loaded. Loading official rates…");
    setStatus(`Local state could not be loaded: ${errorMessage(error)}`, "error");
  }

  void refreshRates();
  const currentWindow = window.__TAURI__?.window?.getCurrentWindow?.();
  if (currentWindow?.onCloseRequested) {
    currentWindow.onCloseRequested(async (event) => {
      if (closeInProgress) return;
      event.preventDefault();
      await saveInputs();
      closeInProgress = true;
      await currentWindow.close();
    }).catch(() => {});
  }
}

void restoreStateAndRefresh();
