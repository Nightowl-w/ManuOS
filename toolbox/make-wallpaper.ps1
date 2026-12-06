param([int]$w,[int]$h,[string]$outPath)
Add-Type -AssemblyName System.Drawing
$bmp=New-Object System.Drawing.Bitmap $w,$h
$g=[System.Drawing.Graphics]::FromImage($bmp)
$g.SmoothingMode='HighQuality'; $g.TextRenderingHint='AntiAliasGridFit'
$rect=New-Object System.Drawing.Rectangle 0,0,$w,$h
$lg=New-Object System.Drawing.Drawing2D.LinearGradientBrush $rect,([System.Drawing.Color]::FromArgb(5,5,8)),([System.Drawing.Color]::FromArgb(24,18,24)),45.0
$g.FillRectangle($lg,$rect)
function Glow($cx,$cy,$r,$c,$a){ $p=New-Object System.Drawing.Drawing2D.GraphicsPath; $p.AddEllipse($cx-$r,$cy-$r,2*$r,2*$r); $b=New-Object System.Drawing.Drawing2D.PathGradientBrush $p; $b.CenterColor=[System.Drawing.Color]::FromArgb($a,$c[0],$c[1],$c[2]); $b.SurroundColors=@([System.Drawing.Color]::FromArgb(0,$c[0],$c[1],$c[2])); $g.FillPath($b,$p)}
$u=$w/3840.0
Glow ($w*0.77) ($h*0.30) (1400*$u) @(150,24,36) 70
Glow ($w*0.22) ($h*0.81) (1200*$u) @(110,18,40) 60
Glow ($w/2) ($h*0.40) (800*$u) @(236,44,56) 22

# ---------- AI eagle emblem (cut-out PNG) ----------
$acc=[System.Drawing.Color]::FromArgb(255,236,44,56)
$logo=[System.Drawing.Image]::FromFile("C:\Users\yotri\Desktop\Manu-OS\toolbox\eagle-cutout.png")
$lh=$h*0.54; $lw=$lh*$logo.Width/$logo.Height; $lx=($w-$lw)/2; $ly=$h*0.10
# soft red glow behind
$gp=New-Object System.Drawing.Drawing2D.GraphicsPath; $gp.AddEllipse([single]($w/2-$lw*0.62),[single]($ly+$lh*0.5-$lh*0.62),[single]($lw*1.24),[single]($lh*1.24))
$gb=New-Object System.Drawing.Drawing2D.PathGradientBrush $gp; $gb.CenterColor=[System.Drawing.Color]::FromArgb(70,236,44,56); $gb.SurroundColors=@([System.Drawing.Color]::FromArgb(0,236,44,56)); $g.FillPath($gb,$gp)
$g.InterpolationMode='HighQualityBicubic'
$g.DrawImage($logo,[single]$lx,[single]$ly,[single]$lw,[single]$lh)
$logo.Dispose()
# ---------- name (smaller, lower) ----------
$font=New-Object System.Drawing.Font("Bahnschrift",[single]($w*0.044),[System.Drawing.FontStyle]::Bold,[System.Drawing.GraphicsUnit]::Pixel)
$sub=New-Object System.Drawing.Font("Segoe UI",[single](38*$u),[System.Drawing.FontStyle]::Regular,[System.Drawing.GraphicsUnit]::Pixel)
$sf=[System.Drawing.StringFormat]::GenericTypographic
$sp=$w*0.0055
$items=@(@("M",0),@("a",0),@("n",0),@("u",0),@(" ",1),@("O",2),@("S",2))
$white=[System.Drawing.Color]::FromArgb(245,247,252)
$widths=@(); $tot=0
foreach($it in $items){ $cw= if($it[0] -eq " "){ $w*0.014 } else { $g.MeasureString($it[0],$font,9999,$sf).Width }; $widths+=$cw; $tot+=$cw+$sp }; $tot-=$sp
$x=($w-$tot)/2; $y=$h*0.700
for($i=0;$i -lt $items.Count;$i++){ if($items[$i][0] -ne " "){ $col= if($items[$i][1] -eq 2){$acc}else{$white}; $g.DrawString($items[$i][0],$font,(New-Object System.Drawing.SolidBrush $col),$x,$y,$sf) }; $x+=$widths[$i]+$sp }
$pen=New-Object System.Drawing.Pen ([System.Drawing.Color]::FromArgb(190,236,44,56)),([single][Math]::Max(1,3*$u))
$ly2=$h*0.700+($w*0.044)+60*$u; $lw2=300*$u; $g.DrawLine($pen,($w-$lw2)/2,$ly2,($w+$lw2)/2,$ly2)
$t="M I N I M A L     ·     F A S T     ·     C L E A N"; $tw=$g.MeasureString($t,$sub,9999,$sf).Width
$g.DrawString($t,$sub,(New-Object System.Drawing.SolidBrush ([System.Drawing.Color]::FromArgb(150,205,200,205))),($w-$tw)/2,$ly2+34*$u,$sf)
$g.Dispose()
if($outPath -like '*.jpg'){ $enc=[System.Drawing.Imaging.ImageCodecInfo]::GetImageEncoders() | Where-Object { $_.MimeType -eq 'image/jpeg' }; $ep=New-Object System.Drawing.Imaging.EncoderParameters(1); $ep.Param[0]=New-Object System.Drawing.Imaging.EncoderParameter([System.Drawing.Imaging.Encoder]::Quality,[long]94); $bmp.Save($outPath,$enc,$ep) } else { $bmp.Save($outPath,[System.Drawing.Imaging.ImageFormat]::Png) }
$bmp.Dispose()










