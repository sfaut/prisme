/**
 * Entry point of the interface: reads the display settings of the user
 * (theme, active editor, console) and the settings, which hold the language, then mounts the root component with
 * Pinia, so that the interface starts as the user left it.
 */
import './assets/main.css'
import '@/utils/colorMode'

import { createApp } from 'vue'
import { createPinia } from 'pinia'
import App from './App.vue'
import { i18n, setupLanguage } from './i18n'
import { useSettingsStore } from './stores/settings'
import { useUserDisplayStore } from './stores/userDisplay'

const app = createApp(App)
const pinia = createPinia()

app.use(pinia)
app.use(i18n)

// The language is a setting of the user: the page waits for it, to open in the right one. When
// the settings cannot be read, the language of the browser is used.
void Promise.all([
  useUserDisplayStore(pinia).load(),
  useSettingsStore(pinia)
    .load()
    .catch(() => setupLanguage(null)),
]).finally(() => app.mount('#app'))
