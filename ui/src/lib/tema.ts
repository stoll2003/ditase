export const temas = { sistema: "Sistema", claro: "Claro", escuro: "Escuro" };
export type Tema = keyof typeof temas;

const chave = "ditase.tema";
const sistema = window.matchMedia("(prefers-color-scheme: dark)");

function lerTema(): Tema {
  try {
    const valor = localStorage.getItem(chave);
    if (valor === "claro" || valor === "escuro") return valor;
  } catch {
    // A janela ainda pode trocar de tema sem armazenamento persistente.
  }
  return "sistema";
}

let atual = lerTema();
export const temaAtual = () => atual;

function aplicar() {
  const escuro = atual === "escuro" || (atual === "sistema" && sistema.matches);
  document.documentElement.classList.toggle("dark", escuro);
  document.documentElement.style.colorScheme = escuro ? "dark" : "light";
}

export function iniciarTema() {
  const previa = new URLSearchParams(location.search).get("tema");
  if (previa === "claro" || previa === "escuro") atual = previa;
  aplicar();
  sistema.addEventListener("change", aplicar);
}

export function escolherTema(tema: Tema) {
  atual = tema;
  aplicar();
  try {
    localStorage.setItem(chave, tema);
  } catch {
    return false;
  }
  return true;
}
