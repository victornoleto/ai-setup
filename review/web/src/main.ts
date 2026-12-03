import "@fontsource-variable/inter/wght.css";
import "@fontsource-variable/geist-mono/wght.css";
import "@fancyapps/ui/dist/fancybox/fancybox.css";
import "./app.css";
import { mount } from "svelte";
import App from "./App.svelte";
import { aplicarTema, temaInicial } from "./lib/tema";

aplicarTema(temaInicial());
mount(App, { target: document.getElementById("app")! });
