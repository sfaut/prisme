/**
 * Entry point of the interface: reads the display settings of the user
 * (theme, active editor, console) and loads the language, then mounts the root component with
 * Pinia, so that the interface starts as the user left it.
 */
import './assets/main.css'
import '@/utils/colorMode'

import { createApp } from 'vue'
import { createPinia } from 'pinia'
import App from './App.vue'
import { i18n, setupLanguage } from './i18n'
import { useUserDisplayStore } from './stores/userDisplay'

const app = createApp(App)
const pinia = createPinia()

app.use(pinia)
app.use(i18n)

void Promise.all([useUserDisplayStore(pinia).load(), setupLanguage(null)]).finally(() =>
  app.mount('#app'),
)
