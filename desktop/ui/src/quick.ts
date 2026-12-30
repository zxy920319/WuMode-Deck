import { createApp } from "vue";
import Panel from "./WazaQuick.vue";
import { syncLanguage } from "./i18n";
import "./design/tokens.css";
syncLanguage();
document.body.style.margin = "0";
createApp(Panel).mount("#app");
