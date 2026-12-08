import { mount } from "svelte";
import "./app.css";
import App from "./App.svelte";

// xterm.js mierzy szerokość znaku przy otwarciu terminala - czcionka musi być już wczytana.
await Promise.all([document.fonts.load('13px "JetBrains Mono"'), document.fonts.load('13px "Inter"')]).catch(() => {});

export default mount(App, { target: document.getElementById("app")! });
