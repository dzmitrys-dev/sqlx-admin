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

document.addEventListener("DOMContentLoaded", () => {
  const light = document.documentElement.dataset.theme === "light";
  document.querySelectorAll("[data-theme-label]").forEach((label) => {
    label.textContent = light ? "Switch to dark theme" : "Switch to light theme";
  });
});
