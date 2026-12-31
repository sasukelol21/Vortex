package com.vortex.music.ui.components

import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.FastOutSlowInEasing
import androidx.compose.animation.core.LinearEasing
import androidx.compose.animation.core.RepeatMode
import androidx.compose.animation.core.Spring
import androidx.compose.animation.core.animateFloat
import androidx.compose.animation.core.infiniteRepeatable
import androidx.compose.animation.core.rememberInfiniteTransition
import androidx.compose.animation.core.spring
import androidx.compose.animation.core.tween
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.rounded.QueueMusic
import androidx.compose.material.icons.rounded.Favorite
import androidx.compose.material.icons.rounded.FavoriteBorder
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.SwipeToDismissBox
import androidx.compose.material3.SwipeToDismissBoxValue
import androidx.compose.material3.Text
import androidx.compose.material3.rememberSwipeToDismissBoxState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.compositionLocalOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.scale
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.vortex.music.R
import com.vortex.music.ui.theme.VortexPalette
import com.vortex.music.ui.theme.vShape
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch

val LocalAnimationsEnabled = compositionLocalOf { true }
val LocalIsPlaying = compositionLocalOf { false }

/** Opening animation: the logo spins in, stays a moment and fades away. Tap to skip. */
@Composable
fun VortexIntro(palette: VortexPalette, onDone: () -> Unit) {
    val enter = remember { Animatable(0f) }
    val fade = remember { Animatable(1f) }
    val done by rememberUpdatedState(onDone)
    LaunchedEffect(Unit) {
        enter.animateTo(1f, tween(900, easing = FastOutSlowInEasing))
        delay(600L)
        fade.animateTo(0f, tween(450))
        done()
    }
    Box(
        modifier = Modifier
            .fillMaxSize()
            .graphicsLayer { alpha = fade.value }
            .background(palette.deep)
            .clickable(
                interactionSource = remember { MutableInteractionSource() },
                indication = null,
            ) { done() },
        contentAlignment = Alignment.Center,
    ) {
        Column(horizontalAlignment = Alignment.CenterHorizontally) {
            Image(
                painter = painterResource(id = R.drawable.vortex_logo),
                contentDescription = "Vortex",
                modifier = Modifier
                    .size(160.dp)
                    .graphicsLayer {
                        val p = enter.value
                        rotationZ = -200f * (1f - p)
                        scaleX = 0.3f + 0.7f * p
                        scaleY = 0.3f + 0.7f * p
                        alpha = p
                    },
            )
            Spacer(Modifier.height(24.dp))
            Text(
                "VORTEX",
                color = palette.ink,
                fontSize = 30.sp,
                fontWeight = FontWeight.ExtraBold,
                letterSpacing = 6.sp,
                modifier = Modifier.graphicsLayer { alpha = enter.value },
            )
        }
    }
}

/** Little bars shown over the cover of the song that is playing. */
@Composable
fun PlayingBars(color: Color, modifier: Modifier = Modifier) {
    val moving = LocalIsPlaying.current && LocalAnimationsEnabled.current
    Row(
        modifier = modifier.height(18.dp),
        horizontalArrangement = Arrangement.spacedBy(3.dp),
        verticalAlignment = Alignment.Bottom,
    ) {
        if (moving) {
            val transition = rememberInfiniteTransition(label = "bars")
            listOf(420, 560, 360, 500).forEach { ms ->
                val h by transition.animateFloat(
                    initialValue = 0.25f,
                    targetValue = 1f,
                    animationSpec = infiniteRepeatable(tween(ms, easing = LinearEasing), RepeatMode.Reverse),
                    label = "bar",
                )
                Box(Modifier.width(3.dp).fillMaxHeight(h).background(color))
            }
        } else {
            listOf(0.4f, 0.8f, 0.55f, 0.7f).forEach { h ->
                Box(Modifier.width(3.dp).fillMaxHeight(h).background(color))
            }
        }
    }
}

/** Like heart that bounces when a song is liked. */
@Composable
fun LikeIcon(liked: Boolean, tint: Color, modifier: Modifier = Modifier) {
    val animations = LocalAnimationsEnabled.current
    val pop = remember { Animatable(1f) }
    var previous by remember { mutableStateOf(liked) }
    LaunchedEffect(liked) {
        val justLiked = liked && !previous
        previous = liked
        if (justLiked && animations) {
            pop.snapTo(0.5f)
            pop.animateTo(1f, spring(dampingRatio = 0.3f, stiffness = Spring.StiffnessMedium))
        } else {
            pop.snapTo(1f)
        }
    }
    Icon(
        imageVector = if (liked) Icons.Rounded.Favorite else Icons.Rounded.FavoriteBorder,
        contentDescription = "Me gusta",
        tint = tint,
        modifier = modifier.scale(pop.value),
    )
}

/** Swipe a song to the right to add it to the queue; the row stays in place. */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun SwipeToQueue(
    palette: VortexPalette,
    label: String,
    onQueue: () -> Unit,
    content: @Composable () -> Unit,
) {
    val queue by rememberUpdatedState(onQueue)
    val scope = androidx.compose.runtime.rememberCoroutineScope()
    val state = rememberSwipeToDismissBoxState(
        confirmValueChange = { value ->
            if (value == SwipeToDismissBoxValue.StartToEnd) scope.launch { queue() }
            false
        },
    )
    SwipeToDismissBox(
        state = state,
        enableDismissFromEndToStart = false,
        backgroundContent = {
            if (state.dismissDirection == SwipeToDismissBoxValue.StartToEnd) {
                Row(
                    modifier = Modifier
                        .fillMaxSize()
                        .padding(horizontal = 10.dp)
                        .clip(vShape(14.dp))
                        .background(palette.accent)
                        .padding(horizontal = 16.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Icon(Icons.AutoMirrored.Rounded.QueueMusic, null, tint = Color(0xFF0E0818))
                    Spacer(Modifier.width(8.dp))
                    Text(label, color = Color(0xFF0E0818), fontSize = 13.sp, fontWeight = FontWeight.Bold)
                }
            }
        },
    ) {
        content()
    }
}
