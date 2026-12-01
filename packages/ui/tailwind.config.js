export default {
  content: ["./apps/web/index.html", "./apps/web/src/**/*.{ts,tsx}", "./packages/**/*.{ts,tsx}"],
  safelist: [
    "bg-muted-subtle",
    "bg-info-subtle",
    "bg-success-subtle",
    "bg-warning-subtle",
    "bg-danger-subtle",
    "text-on-primary",
    "text-danger"
  ],
  theme: {
    extend: {}
  },
  plugins: []
};
