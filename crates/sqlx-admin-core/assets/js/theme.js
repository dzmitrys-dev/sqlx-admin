// Pre-paint theme: the stored choice wins, otherwise the OS preference.
// Loaded blocking in <head> so data-theme is set before the first paint.
(() => {
  document.documentElement.classList.add("js");
  const stored = localStorage.getItem("sqlx-admin-theme");
  const preferred = matchMedia("(prefers-color-scheme: light)").matches
    ? "light"
    : "dark";
  document.documentElement.dataset.theme =
    stored === "light" || stored === "dark" ? stored : preferred;
})();
