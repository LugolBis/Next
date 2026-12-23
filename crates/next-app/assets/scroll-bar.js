// Le défilement horizontal des blocs, montré et piloté par une barre en bas de l'écran.
//
// Exécuté par `BlockScroll` à chaque fois qu'il apparaît ; tout ce qui est posé ici est attaché à ses
// propres éléments et disparaît donc avec eux.
for (const frame of document.querySelectorAll(".blocks-frame:not([data-bar])")) {
  frame.dataset.bar = "";
  const view = frame.querySelector(".blocks");
  const bar = frame.querySelector(".scroll-bar");
  const thumb = bar.firstElementChild;

  // Le curseur occupe la même part de la piste que l'écran du contenu, sans devenir insaisissable.
  const MIN_LENGTH = 48;
  const geometry = () => {
    const track = bar.clientWidth - 2 * thumb.offsetLeft;
    const max = view.scrollWidth - view.clientWidth;
    const length = Math.min(track, Math.max(MIN_LENGTH, (track * view.clientWidth) / view.scrollWidth));
    return { max, length, travel: Math.max(1, track - length) };
  };

  const draw = () => {
    // Un pixel de trop vient de l'arrondi, pas d'un contenu plus large que l'écran.
    bar.hidden = view.scrollWidth - view.clientWidth <= 1;
    if (bar.hidden) return;
    const { max, length, travel } = geometry();
    thumb.style.width = `${length}px`;
    thumb.style.transform = `translateX(${(travel * view.scrollLeft) / max}px)`;
  };

  // Curseur saisi : il suit le doigt sans sauter. Piste touchée : il vient se centrer sous le doigt.
  let grabbedAt = null;
  const follow = (event) => {
    const { max, travel } = geometry();
    const at = event.clientX - bar.getBoundingClientRect().left - thumb.offsetLeft - grabbedAt;
    view.scrollLeft = (max * at) / travel;
  };
  bar.addEventListener("pointerdown", (event) => {
    const box = thumb.getBoundingClientRect();
    const onThumb = event.clientX >= box.left && event.clientX <= box.right;
    grabbedAt = onThumb ? event.clientX - box.left : box.width / 2;
    bar.setPointerCapture(event.pointerId);
    bar.classList.add("dragging");
    follow(event);
  });
  bar.addEventListener("pointermove", (event) => {
    if (grabbedAt !== null) follow(event);
  });
  const release = () => {
    grabbedAt = null;
    bar.classList.remove("dragging");
  };
  bar.addEventListener("pointerup", release);
  bar.addEventListener("pointercancel", release);

  view.addEventListener("scroll", draw, { passive: true });
  const sizes = new ResizeObserver(draw);
  sizes.observe(view);
  sizes.observe(view.firstElementChild);
  draw();
}
