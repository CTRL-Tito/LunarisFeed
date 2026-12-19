import { mount } from "svelte";
import "@fontsource-variable/dm-sans/index.css";
import "@fontsource-variable/newsreader/index.css";
import "./style.css";
import App from "./App.svelte";
import { desktopControls } from "./shortcuts";
desktopControls();
mount(App, { target: document.getElementById("app")! });
