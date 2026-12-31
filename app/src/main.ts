import "@fontsource-variable/hanken-grotesk";
import { mount } from "svelte";
import App from "./App.svelte";
import { locale } from "./i18n";
import "./style.css";

document.documentElement.lang = locale;
mount(App, { target: document.querySelector("#app")! });
