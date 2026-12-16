<script setup>
import { ref } from "vue";
import Title from "./Title.vue";
import Login from "./Login.vue";
import Forget from "./Forget.vue";
import Note from "./Note.vue";
import New from "./New.vue";

// 0 -- Login
// 1 -- Note
// 2 -- Forget
// 3 -- New
const page = ref(0)
</script>

<template>
  <div class="app-shell">
    <Title />
    <main class="container">
      <Login v-if="page === 0"></Login>
      <Forget v-if="page === 2"></Forget>
      <Note v-if="page === 1"></Note>
      <New v-if="page === 3"></New>
    </main>
  </div>
</template>

<style>
:root {
  font-family: Inter, Avenir, Helvetica, Arial, sans-serif;
  font-size: 16px;
  line-height: 24px;
  font-weight: 400;

  color: #0f0f0f;
  background-color: #f6f6f6;
  --app-border: rgba(15, 23, 42, 0.12);

  font-synthesis: none;
  text-rendering: optimizeLegibility;
  -webkit-font-smoothing: antialiased;
  -moz-osx-font-smoothing: grayscale;
  -webkit-text-size-adjust: 100%;
}

* {
  box-sizing: border-box;
}

html,
body,
#app {
  height: 100%;
}

body {
  margin: 0;
  overflow: hidden;
}

.app-shell {
  display: flex;
  flex-direction: column;
  height: 100%;
  overflow: hidden;
  background: #f6f6f6;
  border: 1px solid var(--app-border);
}

.container {
  display: flex;
  flex: 1;
  flex-direction: column;
  align-items: center;
  min-height: 0;
  padding: 10vh 16px 16px;
  overflow: auto;
}

@media (prefers-color-scheme: dark) {
  :root {
    color: #f6f6f6;
    background-color: #17191d;
    --app-border: rgba(255, 255, 255, 0.1);
  }

  .app-shell {
    background: #17191d;
  }
}
</style>
